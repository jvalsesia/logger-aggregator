mod config;
mod connection;
mod parser;
mod registry;
mod types;

use std::sync::Arc;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tracing::{error, info};
use tracing_subscriber::fmt;

use config::Config;
use registry::Registry;

#[tokio::main]
async fn main() {
    // --- Structured JSON logging (container-friendly) ---
    fmt()
        .json()
        .with_target(false)
        .init();

    let cfg = Config::from_env();
    let registry = Registry::new();
    let shutdown = CancellationToken::new();

    // --- TCP Listener ---
    let listener = TcpListener::bind(&cfg.listen_addr)
        .await
        .expect("failed to bind TCP listener");
    info!(addr = %cfg.listen_addr, "gossip listener started");

    // --- Ctrl+C shutdown handler ---
    let shutdown_trigger = shutdown.clone();
    tokio::spawn(async move {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
        info!("shutdown signal received, draining…");
        shutdown_trigger.cancel();
    });

    // --- Accept loop ---
    loop {
        tokio::select! {
            _ = shutdown.cancelled() => {
                info!("listener shutting down");
                break;
            }
            result = listener.accept() => {
                match result {
                    Ok((stream, addr)) => {
                        let registry = Arc::clone(&registry);
                        let shutdown = shutdown.clone();
                        tokio::spawn(connection::handle(stream, addr, registry, shutdown));
                    }
                    Err(e) => {
                        error!(error = %e, "accept error");
                    }
                }
            }
        }
    }

    // --- Shutdown summary ---
    let total_connections = registry.bytes_received.load(std::sync::atomic::Ordering::Relaxed); // placeholder
    let total_messages = registry.messages_processed.load(std::sync::atomic::Ordering::Relaxed);
    let total_bytes = registry.bytes_received.load(std::sync::atomic::Ordering::Relaxed);

    println!("\n[gossip] Shutdown complete.");
    println!("Total messages processed : {total_messages}");
    println!("Total bytes received     : {total_bytes}");
    let _ = total_connections; // will be replaced with connection counter in a later milestone
}
