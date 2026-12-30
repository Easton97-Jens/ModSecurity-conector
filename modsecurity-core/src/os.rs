// SPDX-License-Identifier: Apache-2.0
//! Operating-system calls that stable `std` does not offer.
//!
//! The C runtime calls POSIX directly. This module is the only place in the
//! crate that does so in Rust, and it does so without `unsafe`:
//! - [`rustix`] (libc backend, so every call goes through the host
//!   process's libc like the C code) provides `openat`, `fcntl`,
//!   `geteuid`/`getegid`, `SO_PEERCRED`, `send(MSG_NOSIGNAL)`, `poll`, the
//!   nonblocking `connect`, `getrandom` and `clock_gettime(CLOCK_MONOTONIC)`;
//! - `nix` provides only `close(2)` with its result, which `std` drops and
//!   rustix offers only as an `unsafe` function. [`close`] accepts owned
//!   descriptors only, so no caller can close a descriptor it does not own.
//!
//! What `std` does offer stays in `std` (`fstat` as `File::metadata`,
//! `fchmod` as `File::set_permissions`, `SO_ERROR` as `take_error`).
//!
//! Like the C runtime, which needs Linux for `SO_PEERCRED` and `getrandom`,
//! the implementation exists on Linux only ([`SUPPORTED`]); elsewhere every
//! call fails with [`std::io::ErrorKind::Unsupported`] (fail closed).
#![forbid(unsafe_code)]

use std::os::fd::{BorrowedFd, OwnedFd};
use std::path::Path;

/// `true` where this module has an implementation (C `__linux__` builds).
pub const SUPPORTED: bool = cfg!(target_os = "linux");

/// `struct ucred` of a connected Unix socket's peer (`SO_PEERCRED`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeerCredentials {
    /// Process id of the peer.
    pub pid: i32,
    /// Effective user id of the peer.
    pub uid: u32,
    /// Effective group id of the peer.
    pub gid: u32,
}

/// The event one [`poll`] call waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interest {
    /// `POLLIN`.
    Read,
    /// `POLLOUT`.
    Write,
}

/// The `revents` of one [`poll`] call. Each C caller classifies them in its
/// own order, so they are reported unclassified.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PollEvents {
    /// The requested event (`POLLIN` or `POLLOUT`).
    pub requested: bool,
    /// `POLLERR`.
    pub error: bool,
    /// `POLLHUP`.
    pub hangup: bool,
    /// `POLLNVAL`.
    pub invalid: bool,
}

/// A non-consuming, nonblocking observation of a connected stream socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SocketReadiness {
    /// No pending bytes and the peer remains open.
    Idle,
    /// At least one byte is pending; its value is not exposed or consumed.
    Data,
    /// The peer ended its write side and no bytes remain.
    PeerClosed,
}

pub use imp::{
    clear_nonblocking, close, connect_unix, effective_gid, effective_uid, fill_random,
    monotonic_ms, open_directory_at, open_private_append_at, open_start_directory,
    peer_credentials, poll, send_no_signal, set_listen_backlog, socket_readiness,
    unix_socket_nonblocking,
};

#[cfg(target_os = "linux")]
mod imp {
    use super::{BorrowedFd, Interest, OwnedFd, Path, PeerCredentials, PollEvents};
    use std::io;

    use rustix::event::{PollFd, PollFlags, Timespec};
    use rustix::fs::{Mode, OFlags, CWD};
    use rustix::io::Errno;
    use rustix::net::{AddressFamily, SendFlags, SocketAddrUnix, SocketFlags, SocketType};

    /// `O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC`.
    const DIRECTORY_FLAGS: OFlags = OFlags::RDONLY
        .union(OFlags::DIRECTORY)
        .union(OFlags::NOFOLLOW)
        .union(OFlags::CLOEXEC);

    /// `geteuid()`.
    #[must_use]
    pub fn effective_uid() -> u32 {
        rustix::process::geteuid().as_raw()
    }

    /// `getegid()`.
    #[must_use]
    pub fn effective_gid() -> u32 {
        rustix::process::getegid().as_raw()
    }

    /// Set the bounded listen queue on an already bound Unix listener.
    pub fn set_listen_backlog(descriptor: BorrowedFd<'_>, backlog: i32) -> io::Result<()> {
        Ok(rustix::net::listen(descriptor, backlog)?)
    }

    /// `open("/")` when `absolute`, else `open(".")`, with
    /// `O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC`.
    pub fn open_start_directory(absolute: bool) -> io::Result<OwnedFd> {
        let start = if absolute { "/" } else { "." };
        Ok(rustix::fs::openat(
            CWD,
            start,
            DIRECTORY_FLAGS,
            Mode::empty(),
        )?)
    }

    /// `openat(directory, name, O_RDONLY | O_DIRECTORY | O_NOFOLLOW |
    /// O_CLOEXEC)`: a symbolic link fails (`ELOOP` or `ENOTDIR`).
    pub fn open_directory_at(directory: BorrowedFd<'_>, name: &str) -> io::Result<OwnedFd> {
        Ok(rustix::fs::openat(
            directory,
            name,
            DIRECTORY_FLAGS,
            Mode::empty(),
        )?)
    }

    /// `openat(directory, name, O_WRONLY | O_APPEND | O_CREAT | O_NONBLOCK |
    /// O_NOFOLLOW | O_CLOEXEC, 0600)`.
    ///
    /// `O_NONBLOCK` makes a FIFO fail (`ENXIO`) instead of blocking; a final
    /// symbolic link fails with `ELOOP`.
    pub fn open_private_append_at(directory: BorrowedFd<'_>, name: &str) -> io::Result<OwnedFd> {
        let flags = OFlags::WRONLY
            | OFlags::APPEND
            | OFlags::CREATE
            | OFlags::NONBLOCK
            | OFlags::NOFOLLOW
            | OFlags::CLOEXEC;
        Ok(rustix::fs::openat(
            directory,
            name,
            flags,
            Mode::from_raw_mode(0o600),
        )?)
    }

    /// `fcntl(F_SETFL, fcntl(F_GETFL) & ~O_NONBLOCK)`.
    pub fn clear_nonblocking(descriptor: BorrowedFd<'_>) -> io::Result<()> {
        let flags = rustix::fs::fcntl_getfl(descriptor)?;
        Ok(rustix::fs::fcntl_setfl(
            descriptor,
            flags - OFlags::NONBLOCK,
        )?)
    }

    /// `close(2)` with its result. The descriptor is closed even when an
    /// error is reported, and never closed twice. The only use of `nix` in
    /// the crate (checked by a test).
    pub fn close<D: Into<OwnedFd>>(descriptor: D) -> io::Result<()> {
        Ok(nix::unistd::close(descriptor.into())?)
    }

    /// `getsockopt(SOL_SOCKET, SO_PEERCRED)`.
    ///
    /// C also fails when the kernel answers with fewer bytes than a
    /// `ucred`; rustix asserts the length instead (a panic, never a wrong
    /// identity). Linux always returns the full structure.
    pub fn peer_credentials(socket: BorrowedFd<'_>) -> io::Result<PeerCredentials> {
        let credentials = rustix::net::sockopt::socket_peercred(socket)?;
        Ok(PeerCredentials {
            pid: credentials.pid.as_raw_nonzero().get(),
            uid: credentials.uid.as_raw(),
            gid: credentials.gid.as_raw(),
        })
    }

    /// One `recv(MSG_PEEK | MSG_DONTWAIT)`, without reading payload into callers.
    /// Interrupted/error calls remain errors, never an assertion of idle state.
    pub fn socket_readiness(socket: BorrowedFd<'_>) -> io::Result<super::SocketReadiness> {
        use rustix::net::RecvFlags;
        let mut byte = [0u8; 1];
        let result =
            rustix::net::recv(socket, &mut byte[..], RecvFlags::PEEK | RecvFlags::DONTWAIT);
        crate::memory::secure_zero(&mut byte);
        match result {
            Ok((0, 0)) => Ok(super::SocketReadiness::PeerClosed),
            Ok(_) => Ok(super::SocketReadiness::Data),
            Err(error) if error == Errno::AGAIN => Ok(super::SocketReadiness::Idle),
            Err(error) => Err(error.into()),
        }
    }

    /// One `send(socket, data, MSG_NOSIGNAL)`: a closed peer is `EPIPE`,
    /// never `SIGPIPE`.
    pub fn send_no_signal(socket: BorrowedFd<'_>, data: &[u8]) -> io::Result<usize> {
        Ok(rustix::net::send(socket, data, SendFlags::NOSIGNAL)?)
    }

    /// One `poll` on one descriptor. `Ok(None)` is a timeout; `EINTR` is
    /// returned as [`io::ErrorKind::Interrupted`] for the caller to decide.
    /// A negative `timeout_ms` waits without limit (C `poll(..., -1)`).
    pub fn poll(
        descriptor: BorrowedFd<'_>,
        interest: Interest,
        timeout_ms: i32,
    ) -> io::Result<Option<PollEvents>> {
        let requested = match interest {
            Interest::Read => PollFlags::IN,
            Interest::Write => PollFlags::OUT,
        };
        let mut descriptors = [PollFd::from_borrowed_fd(descriptor, requested)];
        let timeout = (timeout_ms >= 0).then(|| Timespec {
            tv_sec: i64::from(timeout_ms / 1000),
            tv_nsec: i64::from(timeout_ms % 1000) * 1_000_000,
        });
        if rustix::event::poll(&mut descriptors, timeout.as_ref())? == 0 {
            return Ok(None);
        }
        let revents = descriptors[0].revents();
        Ok(Some(PollEvents {
            requested: revents.intersects(requested),
            error: revents.contains(PollFlags::ERR),
            hangup: revents.contains(PollFlags::HUP),
            invalid: revents.contains(PollFlags::NVAL),
        }))
    }

    /// `socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC | SOCK_NONBLOCK)`.
    pub fn unix_socket_nonblocking() -> io::Result<OwnedFd> {
        Ok(rustix::net::socket_with(
            AddressFamily::UNIX,
            SocketType::STREAM,
            SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
            None,
        )?)
    }

    /// `connect(socket, path)` on a nonblocking Unix socket.
    ///
    /// `Ok(true)` means the connection is still in progress (`EINPROGRESS`):
    /// the caller waits for `POLLOUT` and then checks `SO_ERROR`
    /// (`UnixStream::take_error`). Every other error, including `EAGAIN`
    /// for a full backlog, is returned as is.
    pub fn connect_unix(socket: BorrowedFd<'_>, path: &Path) -> io::Result<bool> {
        let address = SocketAddrUnix::new(path)?;
        match rustix::net::connect(socket, &address) {
            Ok(()) => Ok(false),
            Err(Errno::INPROGRESS) => Ok(true),
            Err(error) => Err(error.into()),
        }
    }

    /// `clock_gettime(CLOCK_MONOTONIC)` in milliseconds (on Linux: since
    /// boot), computed as C does: `tv_sec * 1000 + tv_nsec / 1_000_000` in
    /// `u64`. `None` for a negative time, which every C caller treats like
    /// a failed read.
    #[must_use]
    pub fn monotonic_ms() -> Option<u64> {
        let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
        let seconds = u64::try_from(now.tv_sec).ok()?;
        let nanoseconds = u64::try_from(now.tv_nsec).ok()?;
        Some(
            seconds
                .wrapping_mul(1000)
                .wrapping_add(nanoseconds / 1_000_000),
        )
    }

    /// `getrandom(buf, len, 0)` until `buf` is full, retrying `EINTR`.
    /// Any other failure is an error; there is no fallback source (C
    /// `response_companion_generate_handle`).
    pub fn fill_random(buf: &mut [u8]) -> io::Result<()> {
        let mut offset = 0;
        while offset < buf.len() {
            match rustix::rand::getrandom(&mut buf[offset..], rustix::rand::GetRandomFlags::empty())
            {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(count) => offset += count,
                Err(Errno::INTR) => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use super::{BorrowedFd, Interest, OwnedFd, Path, PeerCredentials, PollEvents};
    use std::io;

    fn unsupported<T>() -> io::Result<T> {
        Err(io::ErrorKind::Unsupported.into())
    }

    /// Unknown here; never matches a real owner check.
    #[must_use]
    pub fn effective_uid() -> u32 {
        u32::MAX
    }

    /// Unknown here; never matches a real owner check.
    #[must_use]
    pub fn effective_gid() -> u32 {
        u32::MAX
    }

    /// Unsupported.
    pub fn set_listen_backlog(_descriptor: BorrowedFd<'_>, _backlog: i32) -> io::Result<()> {
        unsupported()
    }

    /// Unsupported.
    pub fn open_start_directory(_absolute: bool) -> io::Result<OwnedFd> {
        unsupported()
    }

    /// Unsupported.
    pub fn open_directory_at(_directory: BorrowedFd<'_>, _name: &str) -> io::Result<OwnedFd> {
        unsupported()
    }

    /// Unsupported.
    pub fn open_private_append_at(_directory: BorrowedFd<'_>, _name: &str) -> io::Result<OwnedFd> {
        unsupported()
    }

    /// Unsupported.
    pub fn clear_nonblocking(_descriptor: BorrowedFd<'_>) -> io::Result<()> {
        unsupported()
    }

    /// Closes the descriptor, but its result cannot be read here: fails
    /// closed.
    pub fn close<D: Into<OwnedFd>>(descriptor: D) -> io::Result<()> {
        drop(descriptor.into());
        unsupported()
    }

    /// Unsupported.
    pub fn peer_credentials(_socket: BorrowedFd<'_>) -> io::Result<PeerCredentials> {
        unsupported()
    }

    /// Unsupported.
    pub fn socket_readiness(_socket: BorrowedFd<'_>) -> io::Result<super::SocketReadiness> {
        unsupported()
    }

    /// Unsupported.
    pub fn send_no_signal(_socket: BorrowedFd<'_>, _data: &[u8]) -> io::Result<usize> {
        unsupported()
    }

    /// Unsupported.
    pub fn poll(
        _descriptor: BorrowedFd<'_>,
        _interest: Interest,
        _timeout_ms: i32,
    ) -> io::Result<Option<PollEvents>> {
        unsupported()
    }

    /// Unsupported.
    pub fn unix_socket_nonblocking() -> io::Result<OwnedFd> {
        unsupported()
    }

    /// Unsupported.
    pub fn connect_unix(_socket: BorrowedFd<'_>, _path: &Path) -> io::Result<bool> {
        unsupported()
    }

    /// Unsupported.
    pub fn fill_random(_buf: &mut [u8]) -> io::Result<()> {
        unsupported()
    }

    /// Unsupported: no clock, like a failed C read.
    #[must_use]
    pub fn monotonic_ms() -> Option<u64> {
        None
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn the_monotonic_clock_advances() {
        let start = monotonic_ms().expect("CLOCK_MONOTONIC is readable");
        std::thread::sleep(std::time::Duration::from_millis(20));
        let end = monotonic_ms().expect("CLOCK_MONOTONIC is readable");
        assert!(end >= start + 20, "{start} -> {end}");
    }
    use std::fs;
    use std::io::{self, Read, Write};
    use std::os::fd::AsFd;
    use std::os::unix::fs::MetadataExt;
    use std::os::unix::net::UnixStream;

    #[test]
    fn ids_match_the_owner_of_a_new_file() {
        let path = std::env::temp_dir().join(format!("msc-os-ids-{}", std::process::id()));
        let file = fs::File::create(&path).expect("create");
        let status = file.metadata().expect("metadata");
        fs::remove_file(&path).expect("remove");
        assert_eq!(effective_uid(), status.uid());
        assert_eq!(effective_gid(), status.gid());
    }

    #[test]
    fn peer_credentials_of_a_socketpair_are_this_process() {
        let (left, _right) = UnixStream::pair().expect("socketpair");
        let credentials = peer_credentials(left.as_fd()).expect("SO_PEERCRED");
        assert_eq!(
            credentials.pid,
            i32::try_from(std::process::id()).expect("pid")
        );
        assert_eq!(credentials.uid, effective_uid());
        assert_eq!(credentials.gid, effective_gid());
    }

    #[test]
    fn socket_peek_distinguishes_idle_data_and_eof_without_consuming() {
        use std::io::Write;
        let (mut left, mut right) = UnixStream::pair().unwrap();
        assert_eq!(
            socket_readiness(left.as_fd()).unwrap(),
            SocketReadiness::Idle
        );
        right.write_all(b"ab").unwrap();
        assert_eq!(
            socket_readiness(left.as_fd()).unwrap(),
            SocketReadiness::Data
        );
        let mut bytes = [0; 2];
        left.read_exact(&mut bytes).unwrap();
        assert_eq!(bytes, *b"ab");
        assert_eq!(
            socket_readiness(left.as_fd()).unwrap(),
            SocketReadiness::Idle
        );
        drop(right);
        assert_eq!(
            socket_readiness(left.as_fd()).unwrap(),
            SocketReadiness::PeerClosed
        );
    }

    #[test]
    fn send_to_a_closed_peer_is_broken_pipe() {
        let (left, mut right) = UnixStream::pair().expect("socketpair");
        assert_eq!(send_no_signal(left.as_fd(), b"x").expect("send"), 1);
        let mut byte = [0u8; 1];
        right.read_exact(&mut byte).expect("read");
        drop(right);
        let error = send_no_signal(left.as_fd(), b"x").expect_err("closed peer");
        assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
    }

    #[test]
    fn poll_reports_timeout_ready_and_hangup() {
        let (left, mut right) = UnixStream::pair().expect("socketpair");
        assert_eq!(poll(left.as_fd(), Interest::Read, 20).expect("poll"), None);
        let writable = poll(left.as_fd(), Interest::Write, 20).expect("poll");
        assert!(writable.is_some_and(|events| events.requested));
        right.write_all(b"x").expect("write");
        let readable = poll(left.as_fd(), Interest::Read, 20).expect("poll");
        assert!(readable.is_some_and(|events| events.requested && !events.hangup));
        drop(right);
        let closed = poll(left.as_fd(), Interest::Read, 20)
            .expect("poll")
            .expect("events");
        assert!(closed.hangup);
    }

    #[test]
    fn random_bytes_fill_the_whole_buffer() {
        let mut first = [0u8; 64];
        let mut second = [0u8; 64];
        fill_random(&mut first).expect("getrandom");
        fill_random(&mut second).expect("getrandom");
        assert_ne!(first, [0u8; 64]);
        assert_ne!(first, second);
        fill_random(&mut []).expect("empty buffer");
    }

    #[test]
    fn close_reports_success_and_releases_the_descriptor() {
        let (left, _right) = UnixStream::pair().expect("socketpair");
        let raw = std::os::fd::AsRawFd::as_raw_fd(&left);
        let before = fs::read_link(format!("/proc/self/fd/{raw}")).expect("open fd");
        close(left).expect("close");
        let after = fs::read_link(format!("/proc/self/fd/{raw}"));
        assert!(after.map_or(true, |target| target != before));
    }

    /// `nix::unistd::close` also accepts a bare `RawFd`, which would let
    /// safe code close a descriptor it does not own. Only [`close`] here,
    /// which takes owned descriptors, may use `nix`.
    /// `text` names the `nix` crate (`nix::` not preceded by an identifier
    /// character, so `unix::` does not count).
    fn names_nix(text: &str) -> bool {
        text.match_indices("nix::").any(|(index, _)| {
            !text[..index]
                .chars()
                .next_back()
                .is_some_and(|before| before.is_alphanumeric() || before == '_')
        })
    }

    #[test]
    fn nix_detection_ignores_unix_paths() {
        assert!(names_nix("nix::unistd::close"));
        assert!(names_nix("x(::nix::unistd)"));
        assert!(!names_nix("std::os::unix::net"));
    }

    #[test]
    fn nix_is_used_only_in_this_module() {
        fn visit(directory: &std::path::Path, offenders: &mut Vec<String>) {
            for entry in fs::read_dir(directory).expect("read src") {
                let path = entry.expect("entry").path();
                if path.is_dir() {
                    visit(&path, offenders);
                } else if path.extension().is_some_and(|extension| extension == "rs")
                    && !path.ends_with("src/os.rs")
                    && names_nix(&fs::read_to_string(&path).expect("read"))
                {
                    offenders.push(path.display().to_string());
                }
            }
        }
        let mut offenders = Vec::new();
        visit(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut offenders,
        );
        assert!(
            offenders.is_empty(),
            "nix used outside os.rs: {offenders:?}"
        );
    }
}
