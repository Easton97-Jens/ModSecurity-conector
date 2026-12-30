// SPDX-License-Identifier: Apache-2.0
//! Persistent, bounded MSE1 service over the shared Runtime.
#![forbid(unsafe_code)]

#[path = "engine/cli.rs"]
mod cli;
#[path = "engine/payload.rs"]
mod payload;
#[path = "engine/runtime.rs"]
mod runtime;
#[path = "engine/session.rs"]
mod session;

use cli::{Args, Mode};
use modsecurity_connector_native_engine::NativeOps;
use modsecurity_connector_traefik::engine_wire::{read_async, write_async};
use modsecurity_core::{
    error::{Error, ErrorCode},
    os::effective_uid,
    runtime::connector_runtime::{private_directory_ancestors_are_safe, Runtime},
    transaction_contract::ErrorClass,
};
use runtime::failure;
use session::Session;
use std::{
    env, fs, io,
    os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    process::ExitCode,
    rc::Rc,
    time::Duration,
};
use tokio::{
    net::{UnixListener, UnixStream},
    task::{JoinSet, LocalSet},
    time::{timeout_at, Instant},
};

const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_LIFETIME: Duration = Duration::from_secs(300);

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let args = match Args::parse(env::args().skip(1)) {
        Ok(args) => args,
        Err(()) => {
            eprintln!("usage: traefik_engine_service --check-config --config PATH | --serve --config PATH --socket PATH [--max-connections N] [--max-workers N] [--run-id TOKEN]");
            return ExitCode::from(2);
        }
    };
    match LocalSet::new().run_until(run(args)).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // Runtime/rule diagnostics may contain operator paths or native
            // text. Keep this boundary fixed and classified.
            eprintln!("traefik_engine_service=fail error={:?}", error.code);
            ExitCode::FAILURE
        }
    }
}

async fn run(args: Args) -> Result<(), Error> {
    let native = Rc::new(runtime::load(&args)?);
    if args.mode == Mode::Check {
        println!("traefik_engine_config_check=pass");
        return Ok(());
    }
    let path = runtime::socket(&args)?;
    runtime::write_receipt(&native, args.run_id.as_deref())?;
    let (listener, mut socket) =
        bind(&path).map_err(|_| failure(ErrorCode::Io, "private listener setup failed"))?;
    let mut listener = Some(listener);
    let mut connections = JoinSet::<()>::new();
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .map_err(|_| failure(ErrorCode::Io, "termination signal setup failed"))?;
    let interrupt = tokio::signal::ctrl_c();
    tokio::pin!(interrupt);
    let mut accepted = 0usize;
    let mut stopped = false;
    let mut failed = None;
    println!("traefik_engine_service=ready");
    loop {
        if args.maximum_connections != 0 && accepted >= args.maximum_connections {
            // Stop admission at the quota, while still observing termination
            // during the remaining session lifetimes.
            listener.take();
        }
        if listener.is_none() && connections.is_empty() {
            break;
        }
        tokio::select! {
            signal=terminate.recv()=>{
                stopped=true;
                if signal.is_none() {failed=Some(failure(ErrorCode::Io,"termination signal unavailable"));}
                break;
            },
            result=&mut interrupt=>{
                stopped=true;
                if result.is_err() {failed=Some(failure(ErrorCode::Io,"interrupt signal failed"));}
                break;
            },
            completed=connections.join_next(),if !connections.is_empty()=>{
                if completed.is_some_and(|result|result.is_err()) {
                    failed=Some(failure(ErrorCode::Internal,"owner task failed"));break;
                }
            },
            accepted_socket=async {
                if let Some(listener)=&listener { listener.accept().await }
                else { std::future::pending().await }
            }, if listener.is_some()=>{
                let stream=match accepted_socket {
                    Ok((stream,_))=>stream,
                    Err(_)=>{failed=Some(failure(ErrorCode::Io,"private accept failed"));break;},
                };
                // Same bounded service-worker admission as the retained route.
                // These are local I/O futures, not independent native CPU workers.
                if connections.len()>=args.maximum_workers
                    || !stream.peer_cred().is_ok_and(|peer|peer.uid()==effective_uid())
                {drop(stream);continue;}
                connections.spawn_local(serve(stream,Rc::clone(&native),args.run_id.clone()));
                if args.maximum_connections!=0 {accepted+=1;}
            },
        }
    }
    drop(listener);
    if stopped || failed.is_some() {
        connections.shutdown().await;
    }
    socket
        .stop()
        .map_err(|_| failure(ErrorCode::Io, "private endpoint cleanup failed"))?;
    if let Some(error) = failed {
        return Err(error);
    }
    Ok(())
}

struct SocketPath {
    path: PathBuf,
    device: u64,
    inode: u64,
}
impl SocketPath {
    fn stop(&mut self) -> io::Result<()> {
        match fs::symlink_metadata(&self.path) {
            Ok(status)
                if status.file_type().is_socket()
                    && status.dev() == self.device
                    && status.ino() == self.inode =>
            {
                fs::remove_file(&self.path)
            }
            Ok(_) => Err(io::Error::other("private socket identity changed")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }
}
impl Drop for SocketPath {
    fn drop(&mut self) {
        let _ = self.stop();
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
            "MSE1 requires a same-user mode0700 directory",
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

async fn serve(mut stream: UnixStream, native: Rc<Runtime<NativeOps>>, run_id: Option<String>) {
    let mut session = Session::new(&native, run_id.as_deref());
    let expires = Instant::now() + MAX_LIFETIME;
    loop {
        let deadline = expires.min(Instant::now() + IDLE_TIMEOUT);
        let frame = match timeout_at(deadline, read_async(&mut stream)).await {
            Err(_) => {
                session.timed_out();
                return;
            }
            Ok(Ok(None)) => {
                session.peer_closed();
                return;
            }
            Ok(Err(error)) => {
                match error.kind() {
                    io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset => {
                        session.peer_closed()
                    }
                    io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => {
                        session.fail(ErrorClass::Protocol)
                    }
                    _ => session.fail(ErrorClass::Connector),
                }
                return;
            }
            Ok(Ok(Some(frame))) => frame,
        };
        let (result, terminal) = match session.handle(frame) {
            Ok(result) => result,
            Err(_) => {
                session.fail(ErrorClass::Protocol);
                return;
            }
        };
        if Instant::now() >= deadline {
            session.timed_out();
            return;
        }
        match timeout_at(
            deadline,
            write_async(&mut stream, result.opcode, &result.payload),
        )
        .await
        {
            Ok(Ok(())) if !terminal => {}
            Ok(Ok(())) => return,
            Err(_) => {
                session.timed_out();
                return;
            }
            Ok(Err(error)) => {
                if matches!(
                    error.kind(),
                    io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
                ) {
                    session.peer_closed();
                } else {
                    session.fail(ErrorClass::Connector);
                }
                return;
            }
        }
    }
}
