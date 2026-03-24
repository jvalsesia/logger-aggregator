# Gossip — Async TCP Log Aggregator

A multi-threaded, asynchronous TCP log-forwarding server written in Rust. Gossip receives structured plaintext log lines from multiple concurrent clients, parses them into typed entries, batches them, and forwards them to pluggable output targets — while maintaining high throughput and applying natural TCP backpressure.

Built as a learning and portfolio project to demonstrate idiomatic Rust systems programming: Tokio async runtime, shared state with `Arc`, producer-consumer pipelines with bounded MPSC channels, zero-copy parsing with `nom`, structured logging with `tracing`, and container-first deployment.

---

## Project Related
https://github.com/jvalsesia/logger-generator-python

## Architecture

```
TCP Clients
    │
    ▼  tokio::net::TcpListener
┌─────────────────────────────┐
│      Connection Tasks        │  ← one tokio::spawn per client
│  parse → send to channel     │
│  (blocks on full channel     │
│   — backpressure to client)  │
└──────────────┬──────────────┘
               │  tokio::sync::mpsc  (bounded)
               ▼
┌─────────────────────────────┐
│         Writer Task          │  ← single consumer
│  batches by size or time     │
│  dispatches to LogProcessor  │
└──────────────┬──────────────┘
               │
       ┌───────┴────────┐
       ▼                ▼
  ConsoleLogger    FileLogger
  (stdout)         (rotating file)
```

---

## Log Format

Each TCP message is a newline-delimited log line:

```
<ISO8601_TIMESTAMP> <LEVEL> [<SERVICE>] <MESSAGE>\n
```

**Examples:**

```
2026-03-23T14:45:01Z INFO [auth_service] User login successful: id=9928
2026-03-23T14:45:05Z WARN [db_pool] Connection latency exceeding 50ms
2026-03-23T14:45:10Z ERROR [api_gateway] 500 Internal Server Error on /v1/upload
```

Supported log levels: `TRACE`, `DEBUG`, `INFO`, `WARN`, `ERROR`.

Malformed lines are skipped with a `WARN`-level internal log entry.

---

## Key Features

| Feature | Implementation |
|---------|---------------|
| Async TCP listener | `tokio::net::TcpListener`, one `tokio::spawn` per client |
| Shared state | `Arc<Registry>` with atomic counters and `RwLock`-protected connection map |
| Backpressure | Bounded `tokio::sync::mpsc` channel — connection tasks block when full |
| Zero-copy parsing | `nom`-based parser returning `&str` slices into the read buffer |
| Batching | Flush on N messages **or** after T milliseconds, whichever comes first |
| Pluggable outputs | `LogProcessor` trait — `ConsoleLogger` and `FileLogger` |
| File rotation | Rotate log file when size exceeds threshold |
| Graceful shutdown | `CancellationToken` drains the channel before exit; prints final summary |
| Structured logging | `tracing` with JSON output (container-friendly) |
| Observability | Prometheus-compatible `/metrics` HTTP endpoint |
| Container-ready | `Dockerfile` (multi-stage) + `docker-compose.yml` with Python mock client |

---

## Configuration

All parameters are set via environment variables — no config file required.

| Variable | Default | Description |
|----------|---------|-------------|
| `LISTEN_ADDR` | `0.0.0.0:4000` | TCP bind address for log ingestion |
| `METRICS_PORT` | `9090` | Port for the `/metrics` HTTP endpoint |
| `CHANNEL_CAPACITY` | `1024` | MPSC channel buffer depth |
| `BATCH_SIZE` | `100` | Messages per flush |
| `FLUSH_INTERVAL_MS` | `500` | Max milliseconds between flushes |
| `LOG_OUTPUT_DIR` | `./logs` | Directory for `FileLogger` output |
| `LOG_FILE_MAX_BYTES` | `10485760` | File rotation threshold (10 MB) |

---

## Running Locally

**Prerequisites:** Rust 1.80+ (2024 edition)

```bash
# Clone and build
git clone <repo-url>
cd logger-aggregator
cargo build --release

# Run with defaults
./target/release/logger-aggregator

# Run with custom config
LISTEN_ADDR=0.0.0.0:5000 BATCH_SIZE=50 ./target/release/logger-aggregator
```

Send a test log line:

```bash
echo "2026-03-23T14:45:01Z INFO [auth_service] User login successful: id=9928" | nc 127.0.0.1 4000
```

Check metrics:

```bash
curl http://127.0.0.1:9090/metrics
```

---

## Running with Docker

```bash
docker compose up --build
```

This starts:
- **gossip** — the Rust log aggregator server
- **mock-client** — a Python client that spawns N threads, each opening a TCP connection and sending log lines at a configurable rate

Stop cleanly with `Ctrl+C` — the server will drain pending logs before exiting.

---

## Metrics Endpoint

`GET /metrics` returns Prometheus-compatible plaintext:

```
gossip_connections_active 12
gossip_messages_total 1482901
gossip_bytes_total 214783102
gossip_channel_queue_depth 47
```

---

## Project Structure

```
src/
├── main.rs          # Tokio runtime, accept loop, graceful shutdown
├── config.rs        # Environment variable loading
├── registry.rs      # Shared state: active connections + atomic counters
├── connection.rs    # Per-client task: read → parse → send to channel
├── parser.rs        # nom zero-copy log line parser
├── processor.rs     # LogProcessor trait + ConsoleLogger + FileLogger
└── writer.rs        # Writer task: batching, flushing, dispatch
```

---

## Testing

```bash
cargo test
```

Unit tests cover:
- `parser` — valid lines, malformed lines, edge cases
- `file_logger` — rotation triggers at correct byte threshold
- `batcher` — size trigger and time trigger behavior

---

## Planned Features

- **Multi-line log entries** — stack traces spanning multiple lines, terminated by a configurable delimiter (e.g., `--- END TRACE ---`). The `LogEntry` struct already includes a `stack_trace: Option<String>` placeholder.

---

## Crate Dependencies

| Crate | Purpose |
|-------|---------|
| `tokio` | Async runtime, TCP, timers, signals |
| `tokio-util` | `CancellationToken` for graceful shutdown |
| `nom` | Zero-copy log line parsing |
| `tracing` + `tracing-subscriber` | Structured JSON internal logging |
| `axum` | `/metrics` HTTP endpoint |
| `chrono` | ISO8601 timestamp parsing |

---

## License

MIT
