// SPDX-License-Identifier: Apache-2.0
//! Private-path listener and bounded, owner-thread connection admission.

use super::*;
use crate::os;
use crate::runtime::connector_runtime::private_directory_ancestors_are_safe;
use std::cell::Cell;
use std::fs::{self, Permissions};
use std::io::ErrorKind;
use std::os::fd::AsFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::rc::Rc;

struct SocketFile {
    path: PathBuf,
    device: u64,
    inode: u64,
    owner: u32,
}

impl SocketFile {
    fn remove(&self) -> Result<(), Error> {
        let metadata = match fs::symlink_metadata(&self.path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(_) => {
                return Err(super::error(
                    ErrorCode::Io,
                    "MRC1 socket cleanup cannot inspect its path",
                ))
            }
        };
        if !metadata.file_type().is_socket()
            || metadata.dev() != self.device
            || metadata.ino() != self.inode
            || metadata.uid() != self.owner
        {
            return Err(error(
                ErrorCode::HostApiFailure,
                "MRC1 socket path identity changed before cleanup",
            ));
        }
        fs::remove_file(&self.path).map_err(|_| error(ErrorCode::Io, "MRC1 socket cleanup failed"))
    }
}
impl Drop for SocketFile {
    fn drop(&mut self) {
        let _ = self.remove();
    }
}

struct Permit(Rc<Cell<usize>>);
impl Drop for Permit {
    fn drop(&mut self) {
        self.0.set(self.0.get() - 1);
    }
}

/// A connection holding one admission reservation until it is dropped.
/// It stays on its owner's thread, including all native phases and cleanup.
pub struct AcceptedConnection<'s, 'r, O: RuntimeOps> {
    connection: Connection<'s, 'r, O, UnixStream>,
    _permit: Permit,
}
impl<O: RuntimeOps> AcceptedConnection<'_, '_, O> {
    /// Process one deadline-bounded frame/RESULT pair.
    ///
    /// # Errors
    /// The same framing, I/O, lifecycle and backend errors as Connection.
    pub fn serve_next(&mut self) -> Result<(), Error> {
        self.connection.serve_next()
    }
    /// Whether the connection is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.connection.is_open()
    }
    /// Release its live transaction and close its socket. The admission slot
    /// remains reserved until this wrapper's memory is dropped.
    pub fn close(&mut self) {
        self.connection.close();
    }
}

/// Nonblocking private listener. It creates no threads or background workers.
/// Accepted connections may drain after stop_accepting; the registry owner
/// separately controls handoff shutdown and native engine teardown.
pub struct Listener<'s, 'r, O: RuntimeOps> {
    registry: &'s CompanionRegistry<'r, O>,
    socket: Option<UnixListener>,
    file: SocketFile,
    config: Config,
    maximum: usize,
    active: Rc<Cell<usize>>,
}

impl<'s, 'r, O: RuntimeOps> Listener<'s, 'r, O> {
    /// Bind an unused path in a canonical, owned 0700 directory whose ancestors
    /// satisfy the existing shared Runtime path policy. The socket is 0600,
    /// queue length 32, close-on-exec and nonblocking. A fresh self-probe checks
    /// kernel credentials on both ends before the listener is returned.
    ///
    /// # Errors
    /// Invalid limits, unsafe/existing path, unsupported OS, mismatched local
    /// identity, bind/mode/probe or socket-setup failure. No existing file is removed.
    pub fn bind(
        registry: &'s CompanionRegistry<'r, O>,
        path: &Path,
        config: Config,
        maximum: usize,
    ) -> Result<Self, Error> {
        config.validate()?;
        if !(1..=1024).contains(&maximum)
            || !os::SUPPORTED
            || config.expected_peer != (os::effective_uid(), os::effective_gid())
        {
            return Err(error(
                ErrorCode::InvalidConfig,
                "MRC1 listener requires bounded admission and its local UID/GID",
            ));
        }
        let path_text = path
            .to_str()
            .ok_or_else(|| error(ErrorCode::InvalidConfig, "MRC1 socket path requires UTF-8"))?;
        let parent = path.parent().and_then(Path::to_str).ok_or_else(|| {
            error(
                ErrorCode::InvalidConfig,
                "MRC1 socket requires a private parent directory",
            )
        })?;
        if path_text.len() >= SOCKET_SIZE
            || path_text.contains(['\0', '\r', '\n'])
            || !path.is_absolute()
            || path.file_name().is_none()
            || !private_directory_ancestors_are_safe(parent)
        {
            return Err(error(
                ErrorCode::InvalidConfig,
                "MRC1 socket path or ancestors are unsafe",
            ));
        }
        let metadata = fs::symlink_metadata(parent).map_err(|_| {
            error(
                ErrorCode::InvalidConfig,
                "MRC1 private directory is unavailable",
            )
        })?;
        if !metadata.is_dir()
            || metadata.uid() != os::effective_uid()
            || metadata.mode() & 0o777 != 0o700
        {
            return Err(error(
                ErrorCode::InvalidConfig,
                "MRC1 parent directory must be owned and mode 0700",
            ));
        }
        match fs::symlink_metadata(path) {
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            _ => {
                return Err(error(
                    ErrorCode::InvalidConfig,
                    "MRC1 socket path must be unused",
                ))
            }
        }
        let socket = UnixListener::bind(path)
            .map_err(|_| error(ErrorCode::Io, "MRC1 socket bind failed"))?;
        let metadata = fs::symlink_metadata(path)
            .map_err(|_| error(ErrorCode::Io, "MRC1 bound socket identity is unavailable"))?;
        if !metadata.file_type().is_socket() || metadata.uid() != config.expected_peer.0 {
            return Err(error(
                ErrorCode::HostApiFailure,
                "MRC1 bound socket identity is invalid",
            ));
        }
        let file = SocketFile {
            path: path.to_owned(),
            device: metadata.dev(),
            inode: metadata.ino(),
            owner: metadata.uid(),
        };
        fs::set_permissions(path, Permissions::from_mode(0o600))
            .map_err(|_| error(ErrorCode::Io, "MRC1 socket mode setup failed"))?;
        os::set_listen_backlog(socket.as_fd(), 32)
            .map_err(|_| error(ErrorCode::Io, "MRC1 listen queue setup failed"))?;
        socket
            .set_nonblocking(true)
            .map_err(|_| error(ErrorCode::Io, "MRC1 nonblocking listener setup failed"))?;
        let mut probe = super::super::response_companion_client::Client::<UnixStream>::default();
        let mut failure = Error::new(ErrorCode::None);
        if !probe.open(
            path_text,
            config.io_timeout_ms,
            config.expected_peer.0,
            config.expected_peer.1,
            Some(&mut failure),
        ) {
            return Err(failure);
        }
        let (accepted, _) = socket
            .accept()
            .map_err(|_| error(ErrorCode::Io, "MRC1 self-probe accept failed"))?;
        if accepted.peer_identity() != Some(config.expected_peer) {
            return Err(error(
                ErrorCode::Protocol,
                "MRC1 self-probe peer identity is invalid",
            ));
        }
        drop(accepted);
        if !probe.close(Some(&mut failure)) {
            return Err(failure);
        }
        Ok(Self {
            registry,
            socket: Some(socket),
            file,
            config,
            maximum,
            active: Rc::new(Cell::new(0)),
        })
    }

    /// Current connection reservations, including closed wrappers not yet dropped.
    #[must_use]
    pub fn active_connections(&self) -> usize {
        self.active.get()
    }

    /// Accept at most one peer-verified connection. None means no queued peer;
    /// exhausted admission is an explicit refusal, with no new worker/thread.
    ///
    /// # Errors
    /// Closed listener, capacity exhaustion, socket or peer verification failure.
    pub fn accept(&self) -> Result<Option<AcceptedConnection<'s, 'r, O>>, Error> {
        let socket = self
            .socket
            .as_ref()
            .ok_or_else(|| error(ErrorCode::RuntimeUnavailable, "MRC1 listener is stopped"))?;
        if self.active.get() >= self.maximum {
            return Err(error(
                ErrorCode::RuntimeUnavailable,
                "MRC1 connection capacity is exhausted",
            ));
        }
        let stream = match socket.accept() {
            Ok((stream, _)) => stream,
            Err(error) if error.kind() == ErrorKind::WouldBlock => return Ok(None),
            Err(_) => return Err(error(ErrorCode::Io, "MRC1 accept failed")),
        };
        let connection = Connection::new(self.registry, stream, self.config)?;
        self.active.set(self.active.get() + 1);
        Ok(Some(AcceptedConnection {
            connection,
            _permit: Permit(self.active.clone()),
        }))
    }

    /// Stop new admission and remove only the original socket inode. Existing
    /// accepted leases keep their owner and may finish before registry shutdown.
    ///
    /// # Errors
    /// The socket identity changed or unlink/metadata access failed.
    pub fn stop_accepting(&mut self) -> Result<(), Error> {
        self.socket.take();
        self.file.remove()
    }
}
impl<O: RuntimeOps> Drop for Listener<'_, '_, O> {
    fn drop(&mut self) {
        let _ = self.stop_accepting();
    }
}
