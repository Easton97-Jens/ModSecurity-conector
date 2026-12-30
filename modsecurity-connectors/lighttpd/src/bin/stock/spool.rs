// SPDX-License-Identifier: Apache-2.0
//! Pinned private request storage and aggregate disk admission.
//!
//! This owner stays on the local executor. Regular-file operations are
//! synchronous; deadlines bound calls before/after, not inside the filesystem.

use std::{
    cell::Cell,
    fs::File,
    io::{self, Read, Seek, Write},
    os::fd::OwnedFd,
    path::{Component, Path},
    rc::Rc,
};

use modsecurity_core::runtime::connector_runtime::private_directory_ancestors_are_safe;
use rustix::{
    fs::{
        self, AtFlags, FallocateFlags, FileType, FlockOperation, Mode, OFlags, StatVfsMountFlags,
    },
    process::geteuid,
    rand::{getrandom, GetRandomFlags},
};
use tokio::time::Instant;
use zeroize::Zeroizing;

pub(super) struct Budget {
    directory: OwnedFd,
    capacity: usize,
    free_reserve: usize,
    reserved: Cell<usize>,
}

impl Budget {
    pub(super) fn open(path: &str, capacity: usize, free_reserve: usize) -> io::Result<Rc<Self>> {
        if capacity == 0 || free_reserve == 0 {
            return Err(invalid("private request spool configuration is invalid"));
        }
        let directory = pinned_directory(path)?;
        fs::flock(&directory, FlockOperation::NonBlockingLockExclusive)?;
        let filesystem = fs::fstatvfs(&directory)?;
        if filesystem.f_frsize == 0 || filesystem.f_flag.contains(StatVfsMountFlags::RDONLY) {
            return Err(invalid("request spool filesystem is unavailable"));
        }
        // Establish readiness without retaining a pathname or descriptor.
        drop(private_file(&directory)?);
        Ok(Rc::new(Self {
            directory,
            capacity,
            free_reserve,
            reserved: Cell::new(0),
        }))
    }

    pub(super) fn request(self: &Rc<Self>) -> RequestSpool {
        RequestSpool {
            budget: Rc::clone(self),
            file: None,
            reserved: 0,
            length: 0,
            replayed: 0,
            replaying: false,
            failed: false,
        }
    }
}

pub(super) struct RequestSpool {
    budget: Rc<Budget>,
    file: Option<File>,
    reserved: usize,
    length: usize,
    replayed: usize,
    replaying: bool,
    failed: bool,
}

impl RequestSpool {
    pub(super) fn len(&self) -> usize {
        self.length
    }

    /// Reserve disk before the caller delivers any of these bytes to native P2.
    pub(super) fn reserve(&mut self, needed: usize, deadline: Instant) -> io::Result<()> {
        self.reserve_with_postcheck(needed, deadline, |directory, reserve| {
            space(directory, 0, reserve).map(|_| ())
        })
    }

    fn reserve_with_postcheck(
        &mut self,
        needed: usize,
        deadline: Instant,
        postcheck: impl FnOnce(&OwnedFd, usize) -> io::Result<()>,
    ) -> io::Result<()> {
        self.writable()?;
        check_deadline(deadline)?;
        if needed <= self.reserved {
            return Ok(());
        }
        let size = u64::try_from(needed).map_err(|_| overflow())?;
        if size > i64::MAX as u64 {
            return Err(overflow());
        }
        let rounded = space(
            &self.budget.directory,
            needed - self.reserved,
            self.budget.free_reserve,
        )?;
        let total = self.budget.reserved.get();
        if total > self.budget.capacity || rounded > self.budget.capacity - total {
            return Err(no_space());
        }
        if self.file.is_none() {
            self.file = Some(private_file(&self.budget.directory)?);
        }
        let allocation = check_deadline(deadline)
            .and_then(|()| {
                fs::fallocate(
                    self.file.as_ref().unwrap(),
                    FallocateFlags::empty(),
                    0,
                    size,
                )
                .map_err(io::Error::from)
            })
            .and_then(|()| postcheck(&self.budget.directory, self.budget.free_reserve))
            .and_then(|()| check_deadline(deadline));
        if let Err(error) = allocation {
            // Close even a previously grown extent before releasing its charge.
            self.close_and_release();
            self.failed = true;
            return Err(error);
        }
        let total = total.checked_add(rounded).ok_or_else(overflow)?;
        let reserved = self.reserved.checked_add(rounded).ok_or_else(overflow)?;
        self.budget.reserved.set(total);
        self.reserved = reserved;
        Ok(())
    }

    /// Called only after successful reserve and native ingestion of this chunk.
    pub(super) fn write_chunk(&mut self, data: &[u8], deadline: Instant) -> io::Result<()> {
        self.writable()?;
        check_deadline(deadline)?;
        let length = self.length.checked_add(data.len()).ok_or_else(overflow)?;
        if length > self.reserved {
            return Err(invalid("request spool write exceeds its disk reservation"));
        }
        if !data.is_empty() {
            let file = self
                .file
                .as_mut()
                .ok_or_else(|| invalid("request spool is missing"))?;
            if let Err(error) = file.write_all(data) {
                self.failed = true;
                return Err(error);
            }
        }
        self.length = length;
        check_deadline(deadline)
    }

    pub(super) fn rewind(&mut self, deadline: Instant) -> io::Result<()> {
        self.writable()?;
        check_deadline(deadline)?;
        if let Some(file) = &mut self.file {
            file.rewind()?;
        }
        self.replaying = true;
        self.replayed = 0;
        check_deadline(deadline)
    }

    pub(super) fn read_chunk(&mut self, data: &mut [u8], deadline: Instant) -> io::Result<usize> {
        if self.failed || !self.replaying {
            return Err(invalid("request spool is not ready for replay"));
        }
        check_deadline(deadline)?;
        let wanted = data.len().min(self.length - self.replayed);
        if wanted == 0 {
            return Ok(0);
        }
        let file = self
            .file
            .as_mut()
            .ok_or_else(|| invalid("request spool is missing"))?;
        let count = file.read(&mut data[..wanted])?;
        if count == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "request spool ended before replay completed",
            ));
        }
        self.replayed += count;
        check_deadline(deadline)?;
        Ok(count)
    }

    fn writable(&self) -> io::Result<()> {
        if self.failed || self.replaying {
            Err(invalid("request spool no longer accepts body bytes"))
        } else {
            Ok(())
        }
    }

    fn close_and_release(&mut self) {
        drop(self.file.take());
        self.budget
            .reserved
            .set(self.budget.reserved.get() - self.reserved);
        self.reserved = 0;
    }
}

impl Drop for RequestSpool {
    fn drop(&mut self) {
        self.close_and_release();
    }
}

pub(super) fn pinned_directory(path: &str) -> io::Result<OwnedFd> {
    if !private_directory_ancestors_are_safe(path) {
        return Err(invalid("private directory configuration is invalid"));
    }
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut directory = fs::open("/", flags, Mode::empty())?;
    for component in Path::new(path).components() {
        let Component::Normal(name) = component else {
            continue;
        };
        let next = fs::openat(&directory, name, flags, Mode::empty())?;
        let parent = fs::fstat(&directory)?;
        let child = fs::fstat(&next)?;
        let uid = geteuid().as_raw();
        let trusted_parent = parent.st_uid == 0 || parent.st_uid == uid;
        let trusted_child = child.st_uid == 0 || child.st_uid == uid;
        let protected =
            parent.st_mode & 0o022 == 0 || (parent.st_mode & 0o1000 != 0 && child.st_uid == uid);
        if !trusted_parent || !trusted_child || !protected {
            return Err(invalid(
                "private directory ancestor does not protect its child",
            ));
        }
        directory = next;
    }
    let info = fs::fstat(&directory)?;
    if FileType::from_raw_mode(info.st_mode) != FileType::Directory
        || info.st_uid != geteuid().as_raw()
        || info.st_mode & 0o777 != 0o700
    {
        return Err(invalid("directory must be privately owned"));
    }
    Ok(directory)
}

pub(super) fn random_name(prefix: &'static str) -> io::Result<Zeroizing<String>> {
    let mut random = Zeroizing::new([0u8; 16]);
    let mut offset = 0;
    while offset < random.len() {
        match getrandom(&mut random[offset..], GetRandomFlags::empty()) {
            Ok(0) => return Err(invalid("request spool entropy is unavailable")),
            Ok(count) => offset += count,
            Err(rustix::io::Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
    let mut name = Zeroizing::new(String::from(prefix));
    for byte in random.iter() {
        use std::fmt::Write as _;
        write!(&mut *name, "{byte:02x}").map_err(|_| invalid("request spool name failed"))?;
    }
    Ok(name)
}

fn private_file(directory: &OwnedFd) -> io::Result<File> {
    let name = random_name("request-")?;
    let descriptor = fs::openat(
        directory,
        name.as_str(),
        OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::RUSR | Mode::WUSR,
    )?;
    if let Err(error) = fs::unlinkat(directory, name.as_str(), AtFlags::empty()) {
        drop(descriptor);
        let _ = fs::unlinkat(directory, name.as_str(), AtFlags::empty());
        return Err(error.into());
    }
    let info = fs::fstat(&descriptor)?;
    if FileType::from_raw_mode(info.st_mode) != FileType::RegularFile
        || info.st_uid != geteuid().as_raw()
        || info.st_mode & 0o777 != 0o600
        || info.st_nlink != 0
    {
        return Err(invalid("request spool file ownership is invalid"));
    }
    Ok(File::from(descriptor))
}

fn space(directory: &OwnedFd, requested: usize, reserve: usize) -> io::Result<usize> {
    let info = fs::fstatvfs(directory)?;
    let block = usize::try_from(info.f_frsize).map_err(|_| overflow())?;
    if block == 0 || info.f_flag.contains(StatVfsMountFlags::RDONLY) {
        return Err(invalid("request spool filesystem is unavailable"));
    }
    let rounded = requested.checked_add(block - 1).ok_or_else(overflow)? / block;
    let rounded = rounded.checked_mul(block).ok_or_else(overflow)?;
    let available = usize::try_from(info.f_bavail)
        .map_err(|_| overflow())?
        .checked_mul(block)
        .ok_or_else(overflow)?;
    if available < reserve || rounded > available - reserve {
        return Err(no_space());
    }
    Ok(rounded)
}

fn check_deadline(deadline: Instant) -> io::Result<()> {
    if Instant::now() >= deadline {
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "request spool deadline expired",
        ))
    } else {
        Ok(())
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn no_space() -> io::Error {
    rustix::io::Errno::NOSPC.into()
}
fn overflow() -> io::Error {
    rustix::io::Errno::OVERFLOW.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs as stdfs,
        os::unix::fs::{symlink, DirBuilderExt, PermissionsExt},
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
        time::Duration,
    };

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "sp-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            stdfs::DirBuilder::new().mode(0o700).create(&path).unwrap();
            Self(path)
        }
        fn open(&self, capacity: usize, reserve: usize) -> Rc<Budget> {
            Budget::open(self.0.to_str().unwrap(), capacity, reserve).unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = stdfs::remove_dir_all(&self.0);
        }
    }
    fn deadline() -> Instant {
        Instant::now() + Duration::from_secs(3)
    }
    fn block(budget: &Budget) -> usize {
        fs::fstatvfs(&budget.directory)
            .unwrap()
            .f_frsize
            .try_into()
            .unwrap()
    }

    #[test]
    fn private_unlinked_replay_excludes_preallocated_padding() {
        let fixture = Fixture::new();
        let budget = fixture.open(1024 * 1024, 1);
        let mut spool = budget.request();
        assert!(spool.write_chunk(b"x", deadline()).is_err());
        spool.reserve(32, deadline()).unwrap();
        let info = fs::fstat(spool.file.as_ref().unwrap()).unwrap();
        assert_eq!(info.st_nlink, 0);
        assert_eq!(info.st_mode & 0o777, 0o600);
        assert_eq!(info.st_uid, geteuid().as_raw());
        assert_eq!(stdfs::read_dir(&fixture.0).unwrap().count(), 0);
        spool.write_chunk(b"private-body", deadline()).unwrap();
        assert_eq!(spool.len(), 12);
        spool.rewind(deadline()).unwrap();
        assert!(spool.write_chunk(b"x", deadline()).is_err());
        let mut decoded = Vec::new();
        let mut chunk = [0; 7];
        loop {
            let size = spool.read_chunk(&mut chunk, deadline()).unwrap();
            if size == 0 {
                break;
            }
            decoded.extend_from_slice(&chunk[..size]);
        }
        assert_eq!(decoded, b"private-body");
        drop(spool);
        assert_eq!(budget.reserved.get(), 0);
    }

    #[test]
    fn aggregate_reservation_survives_quota_failure_until_descriptor_drop() {
        let fixture = Fixture::new();
        let mut budget = fixture.open(1024 * 1024, 1);
        let block = block(&budget);
        Rc::get_mut(&mut budget).unwrap().capacity = block * 2;
        let mut first = budget.request();
        let mut second = budget.request();
        first.reserve(1, deadline()).unwrap();
        first.write_chunk(b"x", deadline()).unwrap();
        second.reserve(1, deadline()).unwrap();
        assert_eq!(budget.reserved.get(), block * 2);
        assert_eq!(
            first
                .reserve(block + 1, deadline())
                .unwrap_err()
                .raw_os_error(),
            Some(rustix::io::Errno::NOSPC.raw_os_error())
        );
        assert!(first.file.is_some());
        assert_eq!(budget.reserved.get(), block * 2);
        drop(second);
        first.reserve(block + 1, deadline()).unwrap();
        first.write_chunk(&vec![b'x'; block], deadline()).unwrap();
        assert_eq!(first.len(), block + 1);
        drop(first);
        assert_eq!(budget.reserved.get(), 0);
    }

    #[test]
    fn failed_post_allocation_check_closes_grown_extent_before_release() {
        let fixture = Fixture::new();
        let budget = fixture.open(1024 * 1024, 1);
        let mut spool = budget.request();
        spool.reserve(1, deadline()).unwrap();
        spool.write_chunk(b"x", deadline()).unwrap();
        let error = spool
            .reserve_with_postcheck(block(&budget) + 1, deadline(), |_, _| Err(no_space()))
            .unwrap_err();
        assert_eq!(
            error.raw_os_error(),
            Some(rustix::io::Errno::NOSPC.raw_os_error())
        );
        assert!(spool.file.is_none());
        assert_eq!(spool.reserved, 0);
        assert_eq!(budget.reserved.get(), 0);
        assert!(spool.reserve(1, deadline()).is_err());
        drop(spool);
        assert_eq!(budget.reserved.get(), 0);
    }

    #[test]
    fn canonical_private_path_and_exclusive_lifetime_are_required() {
        let fixture = Fixture::new();
        stdfs::set_permissions(&fixture.0, stdfs::Permissions::from_mode(0o750)).unwrap();
        assert!(Budget::open(fixture.0.to_str().unwrap(), 4096, 1).is_err());
        stdfs::set_permissions(&fixture.0, stdfs::Permissions::from_mode(0o700)).unwrap();
        let alias = Fixture::new();
        let link = alias.0.join("alias");
        symlink(&fixture.0, &link).unwrap();
        assert!(Budget::open(link.to_str().unwrap(), 4096, 1).is_err());
        let budget = fixture.open(4096, 1);
        assert!(Budget::open(fixture.0.to_str().unwrap(), 4096, 1).is_err());
        drop(budget);
        drop(fixture.open(4096, 1));
    }

    #[test]
    fn replacing_the_path_cannot_redirect_the_pinned_directory() {
        let fixture = Fixture::new();
        let path = fixture.0.join("spool");
        let original = fixture.0.join("original");
        stdfs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        let budget = Budget::open(path.to_str().unwrap(), 4096, 1).unwrap();
        let inode = fs::fstat(&budget.directory).unwrap().st_ino;
        stdfs::rename(&path, &original).unwrap();
        stdfs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        assert_eq!(fs::stat(original.as_path()).unwrap().st_ino, inode);
        assert_ne!(fs::stat(path.as_path()).unwrap().st_ino, inode);
        let mut spool = budget.request();
        spool.reserve(1, deadline()).unwrap();
        spool.write_chunk(b"x", deadline()).unwrap();
        assert_eq!(fs::fstat(&budget.directory).unwrap().st_ino, inode);
        assert_eq!(stdfs::read_dir(path).unwrap().count(), 0);
        assert_eq!(stdfs::read_dir(original).unwrap().count(), 0);
    }

    #[test]
    fn expired_deadline_free_reserve_and_overflow_never_acquire_disk_charge() {
        let fixture = Fixture::new();
        let budget = fixture.open(usize::MAX, usize::MAX);
        let mut spool = budget.request();
        assert!(spool.reserve(1, deadline()).is_err());
        assert!(spool.file.is_none());
        assert_eq!(budget.reserved.get(), 0);
        drop(spool);
        drop(budget);
        let budget = fixture.open(usize::MAX, 1);
        let mut spool = budget.request();
        let expired = Instant::now() - Duration::from_secs(1);
        assert_eq!(
            spool.reserve(1, expired).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        assert_eq!(
            spool
                .reserve(usize::MAX, deadline())
                .unwrap_err()
                .raw_os_error(),
            Some(rustix::io::Errno::OVERFLOW.raw_os_error())
        );
        assert!(spool.file.is_none());
        assert_eq!(budget.reserved.get(), 0);
    }
}
