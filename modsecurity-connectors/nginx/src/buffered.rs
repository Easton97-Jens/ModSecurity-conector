// SPDX-License-Identifier: Apache-2.0
//! Owned, bounded response capture. No NGINX buffer or request borrow survives a
//! callback. The anonymous spool and its worker reservation live until request
//! pool cleanup, including while downstream still owns the replay buffer.
#![forbid(unsafe_code)]

use std::{
    cell::Cell,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    marker::PhantomData,
    os::unix::fs::{FileExt, MetadataExt, OpenOptionsExt},
    path::Path,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

pub(crate) const MAX_CAPTURE_BYTES: u64 = 8 * 1024 * 1024;
const WORKER_CAPTURE_BYTES: u64 = 8 * MAX_CAPTURE_BYTES;
static NEXT_FILE: AtomicU64 = AtomicU64::new(0);
thread_local! {
    static RESERVED: Cell<u64> = const { Cell::new(0) };
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Capturing,
    Eos,
    Replayed,
    Failed,
}

pub(crate) struct ResponseCapture {
    file: File,
    length: u64,
    charged: u64,
    limit: u64,
    state: State,
    // Worker reservations are thread-local. Moving this owner is prohibited.
    _owner: PhantomData<Rc<()>>,
}

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "invalid buffered response capture state or bound",
    )
}
fn reserve(bytes: u64) -> io::Result<()> {
    RESERVED.with(|slot| {
        let next = slot
            .get()
            .checked_add(bytes)
            .filter(|n| *n <= WORKER_CAPTURE_BYTES)
            .ok_or_else(invalid)?;
        slot.set(next);
        Ok(())
    })
}

fn next_file_id() -> io::Result<u64> {
    let mut previous = NEXT_FILE.load(Ordering::Relaxed);
    loop {
        let next = previous.checked_add(1).ok_or_else(invalid)?;
        match NEXT_FILE.compare_exchange_weak(previous, next, Ordering::Relaxed, Ordering::Relaxed)
        {
            Ok(_) => return Ok(previous),
            Err(observed) => previous = observed,
        }
    }
}

impl ResponseCapture {
    pub(crate) fn new(directory: &Path, limit: u64) -> io::Result<Self> {
        if !(1..=MAX_CAPTURE_BYTES).contains(&limit)
            || !directory.is_absolute()
            || directory.canonicalize()? != directory
        {
            return Err(invalid());
        }
        let metadata = fs::symlink_metadata(directory)?;
        if !metadata.is_dir() || metadata.mode() & 0o777 != 0o700 {
            return Err(invalid());
        }
        let id = next_file_id()?;
        let path = directory.join(format!(".ngx-response-{}-{id}", std::process::id()));
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(&path)?;
        // Unlink before writing any response bytes; never reopen a pathname.
        fs::remove_file(&path)?;
        if file.metadata()?.uid() != metadata.uid() {
            return Err(invalid());
        }
        Ok(Self {
            file,
            length: 0,
            charged: 0,
            limit,
            state: State::Capturing,
            _owner: PhantomData,
        })
    }

    pub(crate) fn append(&mut self, bytes: &[u8]) -> io::Result<()> {
        if self.state != State::Capturing {
            return Err(invalid());
        }
        let result = (|| {
            let count = u64::try_from(bytes.len()).map_err(|_| invalid())?;
            let next = self
                .length
                .checked_add(count)
                .filter(|n| *n <= self.limit)
                .ok_or_else(invalid)?;
            reserve(count)?;
            // Charge before I/O, including a partial write on an error path.
            self.charged += count;
            self.file.write_all(bytes)?;
            self.length = next;
            Ok(())
        })();
        if result.is_err() {
            self.state = State::Failed;
        }
        result
    }

    pub(crate) fn finish(&mut self) -> io::Result<()> {
        if self.state != State::Capturing {
            return Err(invalid());
        }
        self.state = State::Eos;
        Ok(())
    }

    pub(crate) fn len(&self) -> u64 {
        self.length
    }

    /// Copy exactly once into the NGINX request pool, after the engine's EOS
    /// decision allows the original response. File buffers are not injected
    /// after the copy filter: downstream gzip/HTTP filters receive memory.
    pub(crate) fn replay_into(&mut self, output: &mut [u8]) -> io::Result<()> {
        if self.state != State::Eos || output.len() as u64 != self.length {
            return Err(invalid());
        }
        // An incomplete I/O attempt cannot be retried as another output chain.
        self.state = State::Failed;
        let mut copied = 0;
        while copied < output.len() {
            let read = loop {
                match self.file.read_at(&mut output[copied..], copied as u64) {
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    result => break result?,
                }
            };
            if read == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "incomplete response spool",
                ));
            }
            copied += read;
        }
        self.state = State::Replayed;
        Ok(())
    }
}

impl Drop for ResponseCapture {
    fn drop(&mut self) {
        RESERVED.with(|slot| {
            // Only this non-Send owner releases its successful reservations.
            slot.set(
                slot.get()
                    .checked_sub(self.charged)
                    .expect("owned capture reservation"),
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    struct Directory(std::path::PathBuf);
    impl Directory {
        fn new() -> Self {
            let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("ngx-response-test-{}-{id}", std::process::id()));
            fs::create_dir(&path).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            Self(path.canonicalize().unwrap())
        }
    }
    impl Drop for Directory {
        fn drop(&mut self) {
            fs::remove_dir(&self.0).unwrap();
        }
    }

    #[test]
    fn chunks_are_anonymous_and_replayed_once_only_after_eos() {
        let directory = Directory::new();
        let mut capture = ResponseCapture::new(&directory.0, 6).unwrap();
        capture.append(b"abc").unwrap();
        let mut output = [0; 6];
        assert!(capture.replay_into(&mut output).is_err());
        capture.append(b"def").unwrap();
        assert_eq!(capture.len(), 6);
        assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 0);
        assert_eq!(capture.file.metadata().unwrap().mode() & 0o777, 0o600);
        capture.finish().unwrap();
        capture.replay_into(&mut output).unwrap();
        assert_eq!(&output, b"abcdef");
        assert!(capture.replay_into(&mut output).is_err());
        assert!(capture.append(b"g").is_err());
        assert!(capture.finish().is_err());
        drop(capture);
        assert_eq!(RESERVED.with(Cell::get), 0);
    }

    #[test]
    fn over_limit_never_becomes_a_partial_success_and_drop_releases_quota() {
        let directory = Directory::new();
        let mut capture = ResponseCapture::new(&directory.0, 3).unwrap();
        capture.append(b"ab").unwrap();
        assert!(capture.append(b"cd").is_err());
        assert_eq!(capture.len(), 2);
        assert!(capture.finish().is_err());
        assert!(capture.replay_into(&mut [0; 2]).is_err());
        drop(capture);
        assert_eq!(RESERVED.with(Cell::get), 0);
        let mut replacement = ResponseCapture::new(&directory.0, 3).unwrap();
        replacement.append(b"abc").unwrap();
        replacement.finish().unwrap();
        replacement.replay_into(&mut [0; 3]).unwrap();
    }

    #[test]
    fn aggregate_worker_bound_is_held_until_owner_cleanup() {
        let directory = Directory::new();
        reserve(WORKER_CAPTURE_BYTES).unwrap();
        let mut capture = ResponseCapture::new(&directory.0, 1).unwrap();
        assert!(capture.append(b"a").is_err());
        assert_eq!(capture.len(), 0);
        drop(capture);
        assert_eq!(RESERVED.with(Cell::get), WORKER_CAPTURE_BYTES);
        RESERVED.with(|slot| slot.set(0));
        let mut replacement = ResponseCapture::new(&directory.0, 1).unwrap();
        replacement.append(b"a").unwrap();
    }

    #[test]
    fn empty_eos_replays_once_and_bounds_require_explicit_private_directory() {
        let directory = Directory::new();
        let mut capture = ResponseCapture::new(&directory.0, 1).unwrap();
        capture.finish().unwrap();
        capture.replay_into(&mut []).unwrap();
        assert!(capture.replay_into(&mut []).is_err());
        assert!(ResponseCapture::new(&directory.0, 0).is_err());
        assert!(ResponseCapture::new(&directory.0, MAX_CAPTURE_BYTES + 1).is_err());
        fs::set_permissions(&directory.0, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(ResponseCapture::new(&directory.0, 1).is_err());
        fs::set_permissions(&directory.0, fs::Permissions::from_mode(0o700)).unwrap();
    }
}
