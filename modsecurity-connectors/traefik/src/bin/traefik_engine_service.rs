// SPDX-License-Identifier: Apache-2.0
//! Persistent ModSecurity service for Traefik's native MSE1 integration.

#![forbid(unsafe_code)]

#[path = "engine/payload.rs"]
mod payload;
#[path = "engine/session.rs"]
mod session;

use std::{
    env, fs, io,
    os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

use modsecurity_connector_native_engine::LoadedEngine;
use modsecurity_connector_traefik::engine_wire::{read_async, write_async};
use modsecurity_core::{
    os::effective_uid, runtime::connector_runtime::private_directory_ancestors_are_safe,
};
use tokio::{
    net::{UnixListener, UnixStream},
    task::{JoinSet, LocalSet},
    time::{timeout_at, Instant},
};

use session::{LatePolicy, Session};

const CAPACITY: usize = 64;
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_LIFETIME: Duration = Duration::from_secs(300);

#[tokio::main(flavor = "current_thread")]
async fn main() {
    if let Err(error) = LocalSet::new().run_until(run()).await {
        eprintln!("traefik_engine_service: {error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(env::var("TRAEFIK_ENGINE_SOCKET")?);
    let rules = env::var("TRAEFIK_ENGINE_RULES_FILE")?;
    let policy = match env::var("TRAEFIK_ENGINE_PHASE4_MODE") {
        Ok(value) if value == "off" => LatePolicy::Off,
        Ok(value) if value == "safe" => LatePolicy::Safe,
        Ok(value) if value == "strict" => LatePolicy::Strict,
        Err(env::VarError::NotPresent) => LatePolicy::Safe,
        _ => return Err("invalid TRAEFIK_ENGINE_PHASE4_MODE".into()),
    };
    let engine = Rc::new(LoadedEngine::load("traefik-engine-service (Rust)", &rules)?);
    let (listener, _socket) = bind(&path)?;
    let mut connections = JoinSet::new();
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let interrupt = tokio::signal::ctrl_c();
    tokio::pin!(interrupt);
    eprintln!("traefik_engine_service listening on {}", path.display());
    loop {
        tokio::select! {
            _ = terminate.recv() => break,
            result = &mut interrupt => {
                result?;
                break;
            }
            _ = connections.join_next(), if !connections.is_empty() => {}
            connection = listener.accept(), if connections.len() < CAPACITY => {
                let (stream, _) = connection?;
                if stream.peer_cred().is_ok_and(|peer| peer.uid() == effective_uid()) {
                    connections.spawn_local(serve(stream, Rc::clone(&engine), policy));
                }
            }
        }
    }
    connections.shutdown().await;
    Ok(())
}

struct SocketPath {
    path: PathBuf,
    device: u64,
    inode: u64,
}

impl Drop for SocketPath {
    fn drop(&mut self) {
        if fs::symlink_metadata(&self.path).is_ok_and(|status| {
            status.file_type().is_socket()
                && status.dev() == self.device
                && status.ino() == self.inode
        }) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn bind(path: &Path) -> io::Result<(UnixListener, SocketPath)> {
    let root = path
        .parent()
        .and_then(Path::to_str)
        .filter(|root| private_directory_ancestors_are_safe(root))
        .ok_or_else(|| io::Error::other("MSE1 requires a canonical private socket directory"))?;
    let status = fs::symlink_metadata(root)?;
    if !path.is_absolute()
        || path.file_name().is_none()
        || status.uid() != effective_uid()
        || status.mode() & 0o777 != 0o700
    {
        return Err(io::Error::other(
            "MSE1 requires a same-user mode 0700 directory",
        ));
    }
    let listener = UnixListener::bind(path)?;
    let status = fs::symlink_metadata(path)?;
    let socket = SocketPath {
        path: path.to_owned(),
        device: status.dev(),
        inode: status.ino(),
    };
    if !status.file_type().is_socket() || status.uid() != effective_uid() {
        return Err(io::Error::other(
            "MSE1 socket ownership changed during bind",
        ));
    }
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    Ok((listener, socket))
}

async fn serve(mut stream: UnixStream, engine: Rc<LoadedEngine>, policy: LatePolicy) {
    let mut session = Session::new(&engine, policy);
    let expires = Instant::now() + MAX_LIFETIME;
    loop {
        let deadline = expires.min(Instant::now() + IDLE_TIMEOUT);
        let Ok(Ok(Some(frame))) = timeout_at(deadline, read_async(&mut stream)).await else {
            return;
        };
        let Ok((result, terminal)) = session.handle(frame) else {
            return;
        };
        if Instant::now() >= deadline {
            return;
        }
        let sent = timeout_at(
            deadline,
            write_async(&mut stream, result.opcode, &result.payload),
        )
        .await;
        if !matches!(sent, Ok(Ok(()))) || terminal {
            return;
        }
    }
}
