use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::TcpStream;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

use crate::registry::Registry;

/// Handles one TCP client connection.
/// Reads lines from the stream and logs them (pipeline wiring comes in later milestones).
pub async fn handle(
    stream: TcpStream,
    addr: SocketAddr,
    registry: Arc<Registry>,
    shutdown: CancellationToken,
) {
    let conn_id = registry.add(addr).await;
    info!(conn_id, %addr, "connection accepted");

    let reader = BufReader::new(stream);
    let mut lines = reader.lines();

    loop {
        tokio::select! {
            // Shutdown signal received — stop reading.
            _ = shutdown.cancelled() => {
                debug!(conn_id, "shutdown signal, closing connection");
                break;
            }
            result = lines.next_line() => {
                match result {
                    Ok(Some(line)) => {
                        let byte_len = line.len() as u64 + 1; // +1 for the stripped '\n'
                        registry.add_bytes(byte_len);

                        // TODO (Milestone 2): parse the line into a LogEntry.
                        // TODO (Milestone 3): send LogEntry into the MPSC channel.
                        debug!(conn_id, raw = %line, "received line");
                    }
                    Ok(None) => {
                        // Client closed the connection.
                        info!(conn_id, %addr, "client disconnected");
                        break;
                    }
                    Err(e) => {
                        warn!(conn_id, error = %e, "read error, closing connection");
                        break;
                    }
                }
            }
        }
    }

    registry.remove(conn_id).await;
}
