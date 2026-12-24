// SPDX-License-Identifier: Apache-2.0
//! Protocol-neutral private Unix listener for owner-driven control services.
//! No threads are created and no native engine handles are stored here. The
//! caller supplies protocol deadlines, connection capacity and session cleanup.

use super::connector_runtime::private_directory_ancestors_are_safe;
use crate::os;
use std::fs::{self, Permissions};
use std::io::{self, ErrorKind};
use std::os::fd::AsFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};

/// A nonblocking private listener that unlinks only its original socket inode.
/// Accepted sockets have kernel-verified local UID/GID and remain independently
/// owned after admission stops. Callers must bound their number and lifetime.
pub struct PrivateListener {
    listener: Option<UnixListener>,
    path: PathBuf,
    device: u64,
    inode: u64,
    identity: (u32, u32),
}

fn refused(kind: ErrorKind, message: &'static str) -> io::Error {
    io::Error::new(kind, message)
}

impl PrivateListener {
    /// Duplicate the owned nonblocking listener for an async protocol adapter.
    ///
    /// Keep this path owner alive until the duplicate stops accepting. The
    /// adapter must verify kernel peer credentials before reading any payload;
    /// `accept` performs that verification for synchronous callers.
    ///
    /// # Errors
    /// The listener has stopped or the descriptor cannot be duplicated.
    pub fn duplicate_nonblocking_listener(&self) -> io::Result<UnixListener> {
        self.listener
            .as_ref()
            .ok_or_else(|| refused(ErrorKind::NotConnected, "private socket is stopped"))?
            .try_clone()
    }

    /// Bind an unused absolute path in a canonical service-owned 0700 directory
    /// with protected ancestors. The socket is 0600, nonblocking and CLOEXEC;
    /// backlog is explicitly bounded to 1..=128. Nothing existing is removed.
    ///
    /// # Errors
    /// Unsupported OS, unsafe/existing path, invalid backlog or socket/mode setup.
    pub fn bind(path: &Path, backlog: i32) -> io::Result<Self> {
        if !os::SUPPORTED {
            return Err(refused(
                ErrorKind::Unsupported,
                "private Unix sockets are unsupported",
            ));
        }
        if !(1..=128).contains(&backlog) {
            return Err(refused(
                ErrorKind::InvalidInput,
                "private socket backlog is invalid",
            ));
        }
        let text = path.to_str().ok_or_else(|| {
            refused(
                ErrorKind::InvalidInput,
                "private socket path requires UTF-8",
            )
        })?;
        let parent = path
            .parent()
            .and_then(Path::to_str)
            .ok_or_else(|| refused(ErrorKind::InvalidInput, "private socket parent is missing"))?;
        if !path.is_absolute()
            || path.file_name().is_none()
            || text.len() >= 108
            || text.contains(['\0', '\r', '\n'])
            || !private_directory_ancestors_are_safe(parent)
        {
            return Err(refused(
                ErrorKind::InvalidInput,
                "private socket path or ancestors are unsafe",
            ));
        }
        let identity = (os::effective_uid(), os::effective_gid());
        let metadata = fs::symlink_metadata(parent)?;
        if !metadata.is_dir() || metadata.uid() != identity.0 || metadata.mode() & 0o777 != 0o700 {
            return Err(refused(
                ErrorKind::PermissionDenied,
                "private socket parent requires local ownership and mode 0700",
            ));
        }
        match fs::symlink_metadata(path) {
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            _ => {
                return Err(refused(
                    ErrorKind::AlreadyExists,
                    "private socket path must be unused",
                ))
            }
        }
        let listener = UnixListener::bind(path)?;
        let metadata = fs::symlink_metadata(path)?;
        if !metadata.file_type().is_socket() || metadata.uid() != identity.0 {
            return Err(refused(
                ErrorKind::PermissionDenied,
                "private socket identity is invalid",
            ));
        }
        // After identity capture every setup error drops this owner, closing
        // admission and removing only the inode created by this invocation.
        let bound = Self {
            listener: Some(listener),
            path: path.into(),
            device: metadata.dev(),
            inode: metadata.ino(),
            identity,
        };
        fs::set_permissions(path, Permissions::from_mode(0o600))?;
        let socket = bound
            .listener
            .as_ref()
            .ok_or_else(|| refused(ErrorKind::NotConnected, "private socket is stopped"))?;
        os::set_listen_backlog(socket.as_fd(), backlog)?;
        socket.set_nonblocking(true)?;
        Ok(bound)
    }

    /// Accept at most one nonblocking socket after verifying kernel UID/GID.
    /// None means no queued connection. No payload is read before verification.
    ///
    /// # Errors
    /// Stopped listener, failed accept/mode/credentials or a foreign peer.
    pub fn accept(&self) -> io::Result<Option<UnixStream>> {
        let listener = self
            .listener
            .as_ref()
            .ok_or_else(|| refused(ErrorKind::NotConnected, "private socket is stopped"))?;
        let (stream, _) = match listener.accept() {
            Ok(accepted) => accepted,
            Err(error) if error.kind() == ErrorKind::WouldBlock => return Ok(None),
            Err(error) => return Err(error),
        };
        stream.set_nonblocking(true)?;
        let peer = os::peer_credentials(stream.as_fd())?;
        if (peer.uid, peer.gid) != self.identity {
            return Err(refused(
                ErrorKind::PermissionDenied,
                "private socket peer identity differs",
            ));
        }
        Ok(Some(stream))
    }

    /// Stop admission and unlink only the original socket. Accepted sockets may
    /// drain independently; the caller owns their session/transaction cleanup.
    ///
    /// # Errors
    /// Path inspection/unlink failed or the inode/type/owner changed.
    pub fn stop(&mut self) -> io::Result<()> {
        self.listener.take();
        let metadata = match fs::symlink_metadata(&self.path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        if !metadata.file_type().is_socket()
            || metadata.dev() != self.device
            || metadata.ino() != self.inode
            || metadata.uid() != self.identity.0
        {
            return Err(refused(
                ErrorKind::PermissionDenied,
                "private socket cleanup identity changed",
            ));
        }
        fs::remove_file(&self.path)
    }
}
impl Drop for PrivateListener {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::fs::DirBuilder;
    use std::os::unix::fs::DirBuilderExt;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "msc-private-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            DirBuilder::new().mode(0o700).create(&path).unwrap();
            Self(path)
        }
        fn socket(&self) -> PathBuf {
            self.0.join("control.sock")
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn local_peer_is_nonblocking_and_drains_after_stop() {
        use std::io::{Read, Write};
        let scratch = Scratch::new();
        let mut listener = PrivateListener::bind(&scratch.socket(), 128).unwrap();
        assert_eq!(
            fs::symlink_metadata(scratch.socket()).unwrap().mode() & 0o777,
            0o600
        );
        assert!(listener.accept().unwrap().is_none());
        let mut client = UnixStream::connect(scratch.socket()).unwrap();
        let mut accepted = listener.accept().unwrap().unwrap();
        let mut byte = [0];
        assert_eq!(
            accepted.read(&mut byte).unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
        listener.stop().unwrap();
        assert!(!scratch.socket().exists());
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            ErrorKind::NotConnected
        );
        client.write_all(b"x").unwrap();
        assert_eq!(accepted.read(&mut byte).unwrap(), 1);
        assert_eq!(byte, [b'x']);
        listener.stop().unwrap();
    }

    #[test]
    fn existing_files_and_replaced_paths_are_never_removed() {
        let scratch = Scratch::new();
        let path = scratch.socket();
        fs::write(&path, b"owned marker").unwrap();
        assert!(PrivateListener::bind(&path, 32).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"owned marker");
        fs::remove_file(&path).unwrap();
        let mut listener = PrivateListener::bind(&path, 32).unwrap();
        fs::remove_file(&path).unwrap();
        fs::write(&path, b"replacement").unwrap();
        assert_eq!(
            listener.stop().unwrap_err().kind(),
            ErrorKind::PermissionDenied
        );
        drop(listener);
        assert_eq!(fs::read(&path).unwrap(), b"replacement");
    }

    #[test]
    fn unsafe_parent_and_backlog_fail_before_binding() {
        let scratch = Scratch::new();
        for backlog in [i32::MIN, 0, 129, i32::MAX] {
            assert!(PrivateListener::bind(&scratch.socket(), backlog).is_err());
            assert!(!scratch.socket().exists());
        }
        fs::set_permissions(&scratch.0, Permissions::from_mode(0o750)).unwrap();
        assert!(PrivateListener::bind(&scratch.socket(), 32).is_err());
        assert!(!scratch.socket().exists());
    }
}
