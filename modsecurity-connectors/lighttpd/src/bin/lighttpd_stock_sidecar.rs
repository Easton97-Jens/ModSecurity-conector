// SPDX-License-Identifier: Apache-2.0
//! Bounded traffic-owning HTTP/1.1 sidecar for unmodified lighttpd.
#![forbid(unsafe_code)]
use std::{cell::Cell, rc::Rc};
use tokio::{
    net::TcpSocket,
    task::{JoinSet, LocalSet},
    time::Instant,
};

#[path = "stock/http_io.rs"]
mod http_io;
#[path = "stock/receipt.rs"]
mod receipt;
#[path = "stock/runtime.rs"]
mod runtime;
#[path = "stock/settings.rs"]
mod settings;
#[path = "stock/spool.rs"]
mod spool;
#[path = "stock/transport.rs"]
mod transport;
#[path = "stock/wire.rs"]
mod wire;

const ACTIVE_LIMIT: usize = 16;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    if let Err(error) = LocalSet::new().run_until(run()).await {
        eprintln!("lighttpd_stock_sidecar: {error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let settings = settings::Settings::load()?;
    let budget = spool::Budget::open(
        &settings.spool_directory,
        settings.spool_capacity,
        settings.spool_free_reserve,
    )
    .map_err(|_| "private request spool unavailable")?;
    let backend = Rc::new(runtime::Backend::load(settings.selection)?);
    let limits = wire::Limits {
        count: backend.configuration().header_count_limit(),
        total: backend.configuration().total_header_limit(),
    }
    .validate()
    .map_err(|_| "Runtime header budgets exceed the stock-lighttpd transport bounds")?;
    if Instant::now().checked_add(settings.timeout).is_none() {
        return Err("stock-lighttpd timeout exceeds the monotonic clock range".into());
    }
    let socket = if settings.listen.is_ipv4() {
        TcpSocket::new_v4()?
    } else {
        TcpSocket::new_v6()?
    };
    socket.set_reuseaddr(true)?;
    socket.bind(settings.listen)?;
    let listener = socket.listen(64)?;
    let address = listener.local_addr()?;
    if address == settings.upstream {
        return Err("the sidecar and upstream cannot use the same address".into());
    }
    let publisher = Rc::new(receipt::Publisher::load());
    let stopping = Rc::new(Cell::new(false));
    let mut connections = JoinSet::new();
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let interrupt = tokio::signal::ctrl_c();
    tokio::pin!(interrupt);
    eprintln!("lighttpd_stock_sidecar listening on {address}");
    let mut failed = false;
    loop {
        tokio::select! {
            _ = terminate.recv() => break,
            result = &mut interrupt => {
                if result.is_err() { failed = true; }
                break;
            }
            result = connections.join_next(), if !connections.is_empty() => {
                if matches!(result, Some(Err(_))) {
                    failed = true;
                    break;
                }
            }
            connection = listener.accept(), if connections.len() < ACTIVE_LIMIT => {
                let (mut client, _) = match connection {
                    Ok(connection) => connection,
                    Err(_) => {
                        failed = true;
                        break;
                    }
                };
                let backend = Rc::clone(&backend);
                let budget = Rc::clone(&budget);
                let publisher = Rc::clone(&publisher);
                let stopping = Rc::clone(&stopping);
                let upstream = settings.upstream;
                let duration = settings.timeout;
                connections.spawn_local(async move {
                    let Some(deadline) = Instant::now().checked_add(duration) else {
                        http_io::stop(&client);
                        return;
                    };
                    match transport::exchange(
                        &mut client, &backend, &budget, upstream, limits, deadline, &stopping,
                    ).await {
                        Ok(outcome) => {
                            if publisher.publish(&outcome).is_err() {
                                eprintln!("lighttpd_stock_sidecar: receipt publication failed");
                            }
                        }
                        Err(()) => eprintln!("lighttpd_stock_sidecar: Runtime finalization failed"),
                    }
                });
            }
        }
    }
    stopping.set(true);
    drop(listener);
    connections.shutdown().await;
    if failed {
        Err("stock-lighttpd listener or local worker failed".into())
    } else {
        Ok(())
    }
}
