// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/event_jsonl.c` and
//! `common/include/msconnector/event_jsonl.h`: one event as a JSONL line,
//! and appending serialized events to a stream.
//!
//! Mapping decisions:
//! - The C `FILE *` stream is any [`Write`]; `fputs` and `fflush` with their
//!   `ferror` checks become `write_all` and `flush`.
//! - The C `error` pointer is optional (`None` is `NULL`). As in C a first
//!   error is sticky: it is never overwritten, and every later call fails
//!   without touching the stream.
//! - `serialized` is a byte slice instead of a C string.
//!
//! Intended deviation from C (crate NUL policy, fails closed):
//! [`file_write`] rejects a `serialized` that contains a NUL byte as
//! unavailable input. C writes the bytes before the NUL and reports success,
//! which leaves a line without its newline in the file.
//!
//! `msconnector_open_private_event_file` and `msconnector_event_file_close`
//! use the POSIX calls of [`crate::os`]:
//! - The C `errno` becomes the returned [`io::Error`]: `EINVAL` is
//!   [`io::ErrorKind::InvalidInput`], `EACCES`
//!   [`io::ErrorKind::PermissionDenied`], `ENOTSUP`
//!   [`io::ErrorKind::Unsupported`]; kernel errors keep their `errno`
//!   (`ELOOP`, `ENOTDIR`, `ENXIO`, `EISDIR`, …).
//! - The C `FILE **` of the close is `&mut Option<File>`. `File` has no
//!   error indicator, so C's `ferror` check has no counterpart: a failed
//!   write was already reported by [`file_write`]. The `close(2)` result is
//!   checked as in C.
//!
//! Intended deviations from C (both fail closed): a path containing a NUL
//! byte is invalid (crate NUL policy; C would use the part before the NUL);
//! the private event file is available on Linux only ([`os::SUPPORTED`]),
//! while C also supports other systems with `O_NOFOLLOW` and `O_DIRECTORY`.

use std::fs::{File, Permissions};
use std::io::{self, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::fs::{MetadataExt, PermissionsExt};

use crate::cbuf;
use crate::error::{Error, ErrorCode};
use crate::event::{self, Event, WriteOutcome};
use crate::event_protocol;
use crate::os;

/// `MSCONNECTOR_EVENT_SINK_PATH_SIZE`: an event file path must be shorter.
pub const EVENT_SINK_PATH_SIZE: usize = 4096;

/// `S_IWGRP | S_IWOTH`.
const GROUP_OR_OTHER_WRITABLE: u32 = 0o022;

/// `source` of every error this module records.
const SOURCE: &str = "event_jsonl";

/// `event_stream_error`: record `code`/`message` unless an error is already
/// set; always `false`.
fn stream_error(error: Option<&mut Error>, code: ErrorCode, message: &str) -> bool {
    if let Some(error) = error.filter(|error| error.code == ErrorCode::None) {
        *error = Error::with(code, message, SOURCE);
    }
    false
}

/// An error is already recorded.
fn has_error(error: Option<&Error>) -> bool {
    error.is_some_and(|error| error.code != ErrorCode::None)
}

/// A failed line: `dst` holds an empty C string.
fn rejected(dst: &mut [u8], truncated: bool) -> WriteOutcome {
    dst[0] = 0;
    WriteOutcome {
        complete: false,
        truncated,
    }
}

/// `msconnector_event_write_jsonl_line`: the canonical JSON of `event`
/// ([`event_protocol::view`]) plus `'\n'`, as a C string in `dst`.
///
/// The original event is serialized first, so that the canonical view can
/// never hide a field the writer would reject. Every failure leaves an
/// empty C string in a non-empty `dst` and `complete` false: an empty
/// `dst` and no room for the newline report `truncated`; a lossy or
/// rejected serialization reports the writer's `truncated`. On success
/// `truncated` is the writer's flag for the canonical event.
#[must_use]
pub fn write_jsonl_line(event: Option<&Event<'_>>, dst: &mut [u8]) -> WriteOutcome {
    if dst.is_empty() {
        return WriteOutcome {
            complete: false,
            truncated: true,
        };
    }
    dst[0] = 0;
    let original = event::write_json_ex(event, dst);
    let canonical = if original.complete {
        event_protocol::view(event)
    } else {
        None
    };
    let Some(canonical) = canonical else {
        return rejected(dst, original.truncated);
    };
    let written = event::write_json_ex(Some(&canonical), dst);
    if !written.complete {
        return rejected(dst, written.truncated);
    }
    let len = cbuf::c_str(dst).len();
    if len + 1 >= dst.len() {
        return rejected(dst, true);
    }
    dst[len] = b'\n';
    dst[len + 1] = 0;
    written
}

/// `msconnector_event_file_write`: append `serialized` to `file` and flush.
///
/// Fails without writing when `error` already holds an error. A missing
/// stream and an empty (or NUL-containing) `serialized` record `Internal`;
/// a failed write or flush records `Io`.
pub fn file_write<W: Write + ?Sized>(
    file: Option<&mut W>,
    serialized: Option<&[u8]>,
    error: Option<&mut Error>,
) -> bool {
    if has_error(error.as_deref()) {
        return false;
    }
    let serialized = serialized.filter(|bytes| !bytes.is_empty() && !bytes.contains(&0));
    let (Some(file), Some(serialized)) = (file, serialized) else {
        return stream_error(
            error,
            ErrorCode::Internal,
            "event stream input is unavailable",
        );
    };
    if file
        .write_all(serialized)
        .and_then(|()| file.flush())
        .is_err()
    {
        return stream_error(error, ErrorCode::Io, "event stream write or flush failed");
    }
    true
}

/// `msconnector_event_write_jsonl_stream`: [`write_jsonl_line`] into
/// `scratch`, then [`file_write`].
///
/// Fails without writing when `error` already holds an error. A line that
/// cannot be built records `EventTooLarge` when the writer reported
/// `truncated`, otherwise `Internal`.
pub fn write_jsonl_stream<W: Write + ?Sized>(
    event: Option<&Event<'_>>,
    file: Option<&mut W>,
    scratch: &mut [u8],
    error: Option<&mut Error>,
) -> bool {
    if has_error(error.as_deref()) {
        return false;
    }
    let line = write_jsonl_line(event, scratch);
    if !line.complete {
        let code = if line.truncated {
            ErrorCode::EventTooLarge
        } else {
            ErrorCode::Internal
        };
        return stream_error(error, code, "event serialization failed");
    }
    file_write(file, Some(cbuf::c_str(scratch)), error)
}

/// `errno = EINVAL`.
fn invalid() -> io::Error {
    io::ErrorKind::InvalidInput.into()
}

/// `errno = EACCES`.
fn denied() -> io::Error {
    io::ErrorKind::PermissionDenied.into()
}

/// C `open_event_parent`: open the directory that holds the last component
/// of `path`, one component at a time without following symbolic links.
///
/// `path` must be nonempty, shorter than [`EVENT_SINK_PATH_SIZE`], free of
/// NUL and must not end in `/`; an empty, `.` or `..` component is invalid.
/// Returns the directory and the last component.
fn open_event_parent(path: &str) -> io::Result<(OwnedFd, &str)> {
    if path.is_empty()
        || path.len() >= EVENT_SINK_PATH_SIZE
        || path.ends_with('/')
        || path.contains('\0')
    {
        return Err(invalid());
    }
    let (absolute, relative) = match path.strip_prefix('/') {
        Some(relative) => (true, relative),
        None => (false, path),
    };
    let mut directory = os::open_start_directory(absolute)?;
    let mut components = relative.split('/').peekable();
    while let Some(component) = components.next() {
        if component.is_empty() || component == "." || component == ".." {
            return Err(invalid());
        }
        if components.peek().is_none() {
            return Ok((directory, component));
        }
        directory = os::open_directory_at(directory.as_fd(), component)?;
    }
    Err(invalid())
}

/// C `validate_event_file`: a regular file owned by `euid`, then mode
/// `0600`.
fn validate_event_file(file: &File, euid: u32) -> io::Result<()> {
    let status = file.metadata()?;
    if !status.file_type().is_file() {
        return Err(invalid());
    }
    if status.uid() != euid {
        return Err(denied());
    }
    file.set_permissions(Permissions::from_mode(0o600))
}

/// `msconnector_open_private_event_file`: open `path` for appending as a
/// private event file.
///
/// No path component may be a symbolic link. The parent directory must be
/// owned by the effective user or root and must not be group- or
/// world-writable; the file is created with mode `0600` if missing, must be
/// a regular file owned by the effective user, and gets mode `0600`. A FIFO
/// fails at once (`ENXIO`) instead of blocking. The returned file is
/// blocking, append-only and close-on-exec.
pub fn open_private_event_file(path: &str) -> io::Result<File> {
    if !os::SUPPORTED {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let (directory, leaf) = open_event_parent(path)?;
    let directory = File::from(directory);
    let status = directory.metadata()?;
    let euid = os::effective_uid();
    // A privilege-dropped host process may append to its own 0600 leaf in a
    // root-owned log directory: root stays trusted, writable parents and
    // non-euid files stay rejected.
    if (status.uid() != euid && status.uid() != 0) || status.mode() & GROUP_OR_OTHER_WRITABLE != 0 {
        return Err(denied());
    }
    let descriptor = os::open_private_append_at(directory.as_fd(), leaf);
    drop(directory);
    let file = File::from(descriptor?);
    validate_event_file(&file, euid)?;
    os::clear_nonblocking(file.as_fd())?;
    Ok(file)
}

/// `msconnector_event_file_close`: close `file` and take it.
///
/// `None` succeeds. A failed `close(2)` records `Io` ("event stream close
/// failed") unless an error is already set, and returns `false`; the file
/// is closed either way. Otherwise the result is whether no error is set.
pub fn file_close(file: &mut Option<File>, error: Option<&mut Error>) -> bool {
    let Some(owned) = file.take() else {
        return true;
    };
    if os::close(owned).is_err() {
        return stream_error(error, ErrorCode::Io, "event stream close failed");
    }
    !has_error(error.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::Status;

    fn event() -> Event<'static> {
        let mut event = Event::new();
        event.meta.event = Some("request_blocked");
        event.meta.message_id = Some("request_blocked");
        event.meta.connector = Some("nginx");
        event.decision.status = Status::Blocked;
        event.http.http_status = 403;
        event
    }

    fn line(event: Option<&Event<'_>>, size: usize) -> (WriteOutcome, Vec<u8>) {
        let mut dst = vec![0xAA; size];
        let outcome = write_jsonl_line(event, &mut dst);
        (outcome, cbuf::c_str(&dst).to_vec())
    }

    /// A writer whose write or flush fails.
    struct Failing {
        on_flush: bool,
    }

    impl Write for Failing {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if self.on_flush {
                Ok(buf.len())
            } else {
                Err(io::Error::other("write"))
            }
        }

        fn flush(&mut self) -> io::Result<()> {
            if self.on_flush {
                Err(io::Error::other("flush"))
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn line_is_canonical_json_plus_newline() {
        let event = event();
        let (outcome, bytes) = line(Some(&event), 4096);
        assert!(outcome.complete && !outcome.truncated);
        let mut canonical = [0u8; 4096];
        let json =
            event::write_json_ex(event_protocol::view(Some(&event)).as_ref(), &mut canonical);
        assert!(json.complete);
        let mut expected = cbuf::c_str(&canonical).to_vec();
        expected.push(b'\n');
        assert_eq!(bytes, expected);
    }

    #[test]
    fn line_needs_room_for_the_newline() {
        let event = event();
        let (_, full) = line(Some(&event), 4096);
        let json_len = full.len() - 1;
        // JSON + '\n' + NUL fits exactly.
        assert!(line(Some(&event), json_len + 2).0.complete);
        // JSON + NUL fits, the newline does not.
        let (outcome, bytes) = line(Some(&event), json_len + 1);
        assert_eq!(
            outcome,
            WriteOutcome {
                complete: false,
                truncated: true
            }
        );
        assert!(bytes.is_empty());
        // Not even the JSON fits.
        assert_eq!(
            line(Some(&event), json_len).0,
            WriteOutcome {
                complete: false,
                truncated: true
            }
        );
    }

    #[test]
    fn missing_inputs() {
        assert_eq!(
            write_jsonl_line(Some(&event()), &mut []),
            WriteOutcome {
                complete: false,
                truncated: true
            }
        );
        assert_eq!(
            line(None, 64),
            (
                WriteOutcome {
                    complete: false,
                    truncated: false
                },
                Vec::new()
            )
        );
    }

    #[test]
    fn rejected_event_leaves_an_empty_line() {
        let mut event = event();
        event.meta.connector = Some("a\0b");
        let (outcome, bytes) = line(Some(&event), 4096);
        assert_eq!(
            outcome,
            WriteOutcome {
                complete: false,
                truncated: true
            }
        );
        assert!(bytes.is_empty());
    }

    #[test]
    fn source_truncation_is_reported_on_success() {
        let mut event = event();
        event.flags.truncated = 1;
        let (outcome, bytes) = line(Some(&event), 4096);
        assert_eq!(
            outcome,
            WriteOutcome {
                complete: true,
                truncated: true
            }
        );
        assert!(bytes.ends_with(b"\n"));
    }

    #[test]
    fn file_write_appends_and_flushes() {
        let mut out = Vec::new();
        let mut error = Error::new(ErrorCode::None);
        assert!(file_write(Some(&mut out), Some(b"{}\n"), Some(&mut error)));
        assert!(file_write(Some(&mut out), Some(b"{}\n"), None));
        assert_eq!(out, b"{}\n{}\n");
        assert_eq!(error.code, ErrorCode::None);
    }

    #[test]
    fn file_write_rejects_unavailable_input() {
        for serialized in [None, Some(&b""[..]), Some(&b"{}\0\n"[..])] {
            let mut out = Vec::new();
            let mut error = Error::new(ErrorCode::None);
            assert!(!file_write(Some(&mut out), serialized, Some(&mut error)));
            assert_eq!(
                error,
                Error::with(
                    ErrorCode::Internal,
                    "event stream input is unavailable",
                    SOURCE
                )
            );
            assert!(out.is_empty());
        }
        let mut error = Error::new(ErrorCode::None);
        assert!(!file_write::<Vec<u8>>(None, Some(b"{}"), Some(&mut error)));
        assert_eq!(error.code, ErrorCode::Internal);
    }

    #[test]
    fn write_and_flush_failures_are_io() {
        for on_flush in [false, true] {
            let mut error = Error::new(ErrorCode::None);
            assert!(!file_write(
                Some(&mut Failing { on_flush }),
                Some(b"{}"),
                Some(&mut error)
            ));
            assert_eq!(
                error,
                Error::with(ErrorCode::Io, "event stream write or flush failed", SOURCE)
            );
        }
    }

    #[test]
    fn first_error_is_sticky() {
        let mut out = Vec::new();
        let mut error = Error::with(ErrorCode::Io, "earlier", "runtime");
        assert!(!file_write(Some(&mut out), Some(b"{}"), Some(&mut error)));
        assert!(!write_jsonl_stream(
            Some(&event()),
            Some(&mut out),
            &mut [0; 4096],
            Some(&mut error)
        ));
        assert!(out.is_empty());
        assert_eq!(error, Error::with(ErrorCode::Io, "earlier", "runtime"));
        // A later failure does not replace the first one.
        let mut error = Error::new(ErrorCode::None);
        assert!(!file_write::<Vec<u8>>(None, Some(b"{}"), Some(&mut error)));
        assert!(!file_write(
            Some(&mut Failing { on_flush: false }),
            Some(b"{}"),
            Some(&mut error)
        ));
        assert_eq!(error.code, ErrorCode::Internal);
    }

    #[test]
    fn stream_writes_the_line() {
        let event = event();
        let mut out = Vec::new();
        let mut scratch = [0u8; 4096];
        let mut error = Error::new(ErrorCode::None);
        assert!(write_jsonl_stream(
            Some(&event),
            Some(&mut out),
            &mut scratch,
            Some(&mut error)
        ));
        assert_eq!(out, line(Some(&event), 4096).1);
        assert_eq!(error.code, ErrorCode::None);
    }

    #[test]
    fn stream_serialization_failures() {
        let event = event();
        let mut out = Vec::new();
        let mut error = Error::new(ErrorCode::None);
        assert!(!write_jsonl_stream(
            Some(&event),
            Some(&mut out),
            &mut [0; 8],
            Some(&mut error)
        ));
        assert_eq!(
            error,
            Error::with(
                ErrorCode::EventTooLarge,
                "event serialization failed",
                SOURCE
            )
        );
        let mut error = Error::new(ErrorCode::None);
        assert!(!write_jsonl_stream(
            None,
            Some(&mut out),
            &mut [0; 64],
            Some(&mut error)
        ));
        assert_eq!(
            error,
            Error::with(ErrorCode::Internal, "event serialization failed", SOURCE)
        );
        assert!(out.is_empty());
    }

    /// Private test directories (mode 0700) under the system temp dir.
    #[cfg(target_os = "linux")]
    mod private_file {
        use super::*;
        use std::fs;
        use std::os::fd::AsRawFd;
        use std::os::unix::fs::{symlink, DirBuilderExt};
        use std::path::{Path, PathBuf};
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::time::{Duration, Instant};

        const ELOOP: i32 = 40;
        const ENOTDIR: i32 = 20;
        const ENXIO: i32 = 6;
        const EISDIR: i32 = 21;
        const O_NONBLOCK: u32 = 0o4000;
        const O_APPEND: u32 = 0o2000;
        const O_CLOEXEC: u32 = 0o2_000_000;

        /// Removes the directory tree when the test ends.
        struct Scratch(PathBuf);

        impl Scratch {
            fn new(name: &str) -> Self {
                static NEXT: AtomicUsize = AtomicUsize::new(0);
                let path = std::env::temp_dir().join(format!(
                    "msc-event-jsonl-{name}-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                fs::DirBuilder::new()
                    .mode(0o700)
                    .create(&path)
                    .expect("create scratch directory");
                // The umask may have removed bits; the mode must be exact.
                fs::set_permissions(&path, Permissions::from_mode(0o700))
                    .expect("set scratch mode");
                Self(path)
            }

            fn path(&self, name: &str) -> PathBuf {
                self.0.join(name)
            }
        }

        impl Drop for Scratch {
            fn drop(&mut self) {
                if let Err(error) = fs::remove_dir_all(&self.0) {
                    eprintln!("cannot remove {}: {error}", self.0.display());
                }
            }
        }

        fn open(path: &Path) -> io::Result<File> {
            open_private_event_file(path.to_str().expect("UTF-8 test path"))
        }

        /// `flags:` of `/proc/self/fdinfo/<fd>` (octal).
        fn descriptor_flags(file: &File) -> u32 {
            let info = fs::read_to_string(format!("/proc/self/fdinfo/{}", file.as_raw_fd()))
                .expect("fdinfo");
            let flags = info
                .lines()
                .find_map(|line| line.strip_prefix("flags:"))
                .expect("flags line");
            u32::from_str_radix(flags.trim(), 8).expect("octal flags")
        }

        fn mode(path: &Path) -> u32 {
            fs::metadata(path).expect("metadata").mode() & 0o7777
        }

        #[test]
        fn creates_a_private_blocking_append_only_file() {
            let scratch = Scratch::new("create");
            let path = scratch.path("events.jsonl");
            let mut file = open(&path).expect("open");
            assert_eq!(mode(&path), 0o600);
            let flags = descriptor_flags(&file);
            assert_eq!(flags & 0o3, 0o1, "O_WRONLY");
            assert_ne!(flags & O_APPEND, 0);
            assert_ne!(flags & O_CLOEXEC, 0);
            assert_eq!(flags & O_NONBLOCK, 0, "O_NONBLOCK is cleared again");
            assert!(file_write(Some(&mut file), Some(b"{}\n"), None));
            assert_eq!(fs::read(&path).expect("read"), b"{}\n");
        }

        #[test]
        fn appends_to_an_existing_file_and_tightens_its_mode() {
            let scratch = Scratch::new("existing");
            let path = scratch.path("events.jsonl");
            fs::write(&path, b"old\n").expect("write");
            fs::set_permissions(&path, Permissions::from_mode(0o644)).expect("chmod");
            let mut file = open(&path).expect("open");
            assert_eq!(mode(&path), 0o600);
            assert!(file_write(Some(&mut file), Some(b"new\n"), None));
            assert_eq!(fs::read(&path).expect("read"), b"old\nnew\n");
        }

        #[test]
        fn relative_paths_walk_from_the_working_directory() {
            // The working directory is shared by all tests, so only a
            // rejection that happens before any file access is checked.
            assert_eq!(
                open_private_event_file("missing-dir/events.jsonl")
                    .expect_err("missing")
                    .kind(),
                io::ErrorKind::NotFound
            );
        }

        #[test]
        fn a_final_symbolic_link_is_rejected() {
            let scratch = Scratch::new("leaf-link");
            let target = scratch.path("target");
            fs::write(&target, b"keep").expect("write");
            fs::set_permissions(&target, Permissions::from_mode(0o644)).expect("chmod");
            symlink(&target, scratch.path("link")).expect("symlink");
            let error = open(&scratch.path("link")).expect_err("link");
            assert_eq!(error.raw_os_error(), Some(ELOOP));
            assert_eq!(fs::read(&target).expect("read"), b"keep");
            assert_eq!(mode(&target), 0o644);
        }

        #[test]
        fn a_symbolic_link_inside_the_path_is_rejected() {
            let scratch = Scratch::new("mid-link");
            fs::create_dir(scratch.path("real")).expect("mkdir");
            symlink(scratch.path("real"), scratch.path("alias")).expect("symlink");
            let error = open(&scratch.path("alias/events.jsonl")).expect_err("link");
            assert!(
                matches!(error.raw_os_error(), Some(ENOTDIR | ELOOP)),
                "{error}"
            );
            assert!(!scratch.path("real/events.jsonl").exists());
        }

        #[test]
        fn a_fifo_fails_at_once_instead_of_blocking() {
            let scratch = Scratch::new("fifo");
            let fifo = scratch.path("fifo");
            let status = std::process::Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .expect("run mkfifo");
            assert!(status.success());
            let start = Instant::now();
            let error = open(&fifo).expect_err("fifo");
            assert_eq!(error.raw_os_error(), Some(ENXIO));
            assert!(start.elapsed() < Duration::from_secs(1));
        }

        #[test]
        fn a_directory_is_not_an_event_file() {
            let scratch = Scratch::new("dir-leaf");
            fs::create_dir(scratch.path("sub")).expect("mkdir");
            let error = open(&scratch.path("sub")).expect_err("directory");
            assert_eq!(error.raw_os_error(), Some(EISDIR));
        }

        #[test]
        fn malformed_paths_are_invalid() {
            let scratch = Scratch::new("malformed");
            fs::create_dir(scratch.path("sub")).expect("mkdir");
            let base = scratch.0.to_str().expect("UTF-8");
            let too_long = format!("/{}", "a".repeat(EVENT_SINK_PATH_SIZE));
            for path in [
                String::new(),
                "/".to_owned(),
                format!("{base}/./events"),
                format!("{base}/sub/../events"),
                format!("{base}//events"),
                format!("{base}/events/"),
                format!("{base}/ev\0ents"),
                too_long,
            ] {
                let error = open_private_event_file(&path).expect_err(&path);
                assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{path:?}");
            }
            assert!(!scratch.path("events").exists());
        }

        #[test]
        fn a_group_or_world_writable_parent_is_rejected() {
            for parent_mode in [0o770, 0o702] {
                let scratch = Scratch::new("writable-parent");
                fs::set_permissions(&scratch.0, Permissions::from_mode(parent_mode))
                    .expect("chmod");
                let error = open(&scratch.path("events")).expect_err("writable parent");
                assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
                assert!(!scratch.path("events").exists());
            }
        }

        /// Ownership checks need a second owner, which only root can create.
        #[test]
        fn foreign_owners_are_rejected_except_a_root_parent() {
            if os::effective_uid() != 0 {
                eprintln!("skipped: needs root to chown");
                return;
            }
            let scratch = Scratch::new("owner");
            let path = scratch.path("events");
            fs::write(&path, b"").expect("write");
            std::os::unix::fs::chown(&path, Some(65_534), None).expect("chown file");
            let error = open(&path).expect_err("foreign file");
            assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);

            let foreign = scratch.path("foreign");
            fs::DirBuilder::new()
                .mode(0o755)
                .create(&foreign)
                .expect("mkdir");
            std::os::unix::fs::chown(&foreign, Some(65_534), None).expect("chown dir");
            let error = open(&foreign.join("events")).expect_err("foreign parent");
            assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        }

        #[test]
        fn close_takes_the_file_and_reports_the_close_result() {
            let scratch = Scratch::new("close");
            let mut file = Some(open(&scratch.path("events")).expect("open"));
            let raw = file.as_ref().expect("file").as_raw_fd();
            let mut error = Error::new(ErrorCode::None);
            assert!(file_close(&mut file, Some(&mut error)));
            assert!(file.is_none());
            assert_eq!(error.code, ErrorCode::None);
            assert!(fs::read_link(format!("/proc/self/fd/{raw}"))
                .map_or(true, |target| target != scratch.path("events")));
            assert!(file_close(&mut file, None), "closing nothing succeeds");
        }

        #[test]
        fn close_with_a_recorded_error_closes_and_fails() {
            let scratch = Scratch::new("close-error");
            let mut file = Some(open(&scratch.path("events")).expect("open"));
            let mut error = Error::with(ErrorCode::Io, "earlier", SOURCE);
            assert!(!file_close(&mut file, Some(&mut error)));
            assert!(file.is_none());
            assert_eq!(error.message.as_deref(), Some("earlier"));
        }
    }

    #[test]
    fn framework_original_transport_provenance_vectors() {
        let excessive_token = "a".repeat(64);
        let mut projected_json = [0xAA; 16384];
        let mut event = Event::new();
        event.meta.timestamp = Some("2026-09-03T00:00:00Z");
        event.meta.level = Some("error");
        event.meta.message_id = Some("MSCONN_EVENT_INTERNAL_ERROR");
        event.meta.event = event.meta.message_id;
        event.meta.connector = Some("event-integrity-smoke");
        event.protocol.stream_reset_code = Some("peer_reset");
        event.protocol.reset_by = Some("upstream");
        event.protocol.reset_code = Some("peer_closed");
        event.flags.timeout_stage = Some("engine");
        event.flags.write_result = Some("ok");
        event.flags.cleanup_reason = Some("normal");

        // P0.1
        assert!(event::transport_provenance_is_valid(Some(&event)));
        let outcome = write_jsonl_line(Some(&event), &mut projected_json);
        // P0.2
        assert!(outcome.complete);
        // P0.3
        assert!(!outcome.truncated);
        let text = std::str::from_utf8(cbuf::c_str(&projected_json)).expect("escaped JSON");
        // P0.4
        assert!(text.contains("\"cleanup_reason\":\"normal\""));
        assert!(text.ends_with('\n'));
        assert_eq!(projected_json[text.len()], 0, "JSONL terminator");

        event.flags.truncated = 1;
        projected_json.fill(0xAA);
        let outcome = write_jsonl_line(Some(&event), &mut projected_json);
        // P1.1
        assert!(outcome.complete);
        // P1.2
        assert!(outcome.truncated);
        let text = std::str::from_utf8(cbuf::c_str(&projected_json)).expect("escaped JSON");
        // P1.3
        assert!(text.contains("\"truncated\":true"));
        assert!(text.ends_with('\n'));
        assert_eq!(projected_json[text.len()], 0, "JSONL terminator");
        event.flags.truncated = 0;

        event.flags.cleanup_reason = Some(&excessive_token);
        // P2.1
        assert!(!event::transport_provenance_is_valid(Some(&event)));
        let event_hash = crate::integrity_event::hash(Some(&event), 0);
        let mut sanitized = event;
        sanitized.protocol.stream_reset_code = None;
        sanitized.protocol.reset_by = None;
        sanitized.protocol.reset_code = None;
        sanitized.flags.timeout_stage = None;
        sanitized.flags.write_result = None;
        sanitized.flags.cleanup_reason = None;
        sanitized.flags.truncated = 1;
        // P3.1
        assert_eq!(
            event_hash,
            crate::integrity_event::hash(Some(&sanitized), 0)
        );
        event.integrity.event_hash = event_hash;
        projected_json.fill(0xAA);
        let outcome = write_jsonl_line(Some(&event), &mut projected_json);
        // P4.1
        assert!(!outcome.complete);
        // P4.2
        assert!(outcome.truncated);
        // P4.3
        assert_eq!(projected_json[0], 0);
    }

    #[test]
    fn framework_original_utf8_smoke_jsonl_vectors() {
        let invalid_utf8 = [b'o', b'k', 0x80, 0xc0, 0xaf, 0];
        let mut json = [0xAA; 16384];
        let mut event = Event::new();
        event.meta.timestamp = Some("2026-08-24T00:00:00Z");
        event.meta.level = Some("error");
        event.meta.message_id = Some("MSCONN_EVENT_INTERNAL_ERROR");
        event.meta.event = event.meta.message_id;
        event.meta.connector = Some("event-json-smoke");
        event.meta.run_id = Some("run\"id");
        event.request.uri = Some(&invalid_utf8[..5]);
        event.protocol.requested_protocol = Some(&invalid_utf8[..5]);

        let outcome = write_jsonl_line(Some(&event), &mut json);
        // J0.1
        assert!(outcome.complete);
        // J0.2
        assert!(!outcome.truncated);
        let text = std::str::from_utf8(cbuf::c_str(&json)).expect("escaped JSON");
        // J0.3
        assert!(text.contains("\\u0080\\u00c0\\u00af"));
        // J0.4
        assert!(text.contains("\"run_id\":\"run\\\"id\""));
        // J0.5
        assert!(text.contains("\"uri\":\"ok\\u0080\\u00c0\\u00af\""));
        // J0.6
        assert!(text.contains("\"requested_protocol\":\"ok\\u0080\\u00c0\\u00af\""));
        assert!(text.ends_with('\n'));
        assert_eq!(json[text.len()], 0, "JSONL terminator");

        event.protocol.requested_protocol = Some(b"h2\"\\test");
        json.fill(0xAA);
        let outcome = write_jsonl_line(Some(&event), &mut json);
        // J1.1
        assert!(outcome.complete);
        // J1.2
        assert!(!outcome.truncated);
        let text = std::str::from_utf8(cbuf::c_str(&json)).expect("escaped JSON");
        // J1.3
        assert!(text.contains("\"requested_protocol\":\"h2\\\"\\\\test\""));
        assert!(text.ends_with('\n'));
        assert_eq!(json[text.len()], 0, "JSONL terminator");

        event.request.uri = Some(&invalid_utf8[..5]);
        event.protocol.requested_protocol = Some(b"h2");
        json.fill(0xAA);
        let outcome = write_jsonl_line(Some(&event), &mut json);
        // J2.1
        assert!(outcome.complete);
        // J2.2
        assert!(!outcome.truncated);
        let text = std::str::from_utf8(cbuf::c_str(&json)).expect("escaped JSON");
        // J2.3
        assert!(text.contains("\"uri\":\"ok\\u0080\\u00c0\\u00af\""));
        assert!(text.ends_with('\n'));
        assert_eq!(json[text.len()], 0, "JSONL terminator");

        event.request.uri = Some(b"/event-json-smoke");
        event.protocol.requested_protocol = Some(&invalid_utf8[..5]);
        json.fill(0xAA);
        let outcome = write_jsonl_line(Some(&event), &mut json);
        // J3.1
        assert!(outcome.complete);
        // J3.2
        assert!(!outcome.truncated);
        let text = std::str::from_utf8(cbuf::c_str(&json)).expect("escaped JSON");
        // J3.3
        assert!(text.contains("\"requested_protocol\":\"ok\\u0080\\u00c0\\u00af\""));
        assert!(text.ends_with('\n'));
        assert_eq!(json[text.len()], 0, "JSONL terminator");

        event.protocol.requested_protocol = Some(b"h2\"\\test");
        json.fill(0xAA);
        let outcome = write_jsonl_line(Some(&event), &mut json);
        // J4.1
        assert!(outcome.complete);
        // J4.2
        assert!(!outcome.truncated);
        let text = std::str::from_utf8(cbuf::c_str(&json)).expect("escaped JSON");
        assert!(text.contains("\"requested_protocol\":\"h2\\\"\\\\test\""));
        assert!(text.ends_with('\n'));
        assert_eq!(json[text.len()], 0, "final stdout JSONL terminator");
    }
}
