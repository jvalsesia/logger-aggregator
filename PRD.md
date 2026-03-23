# Product Requirements Document — Gossip Log Aggregator

**Version:** 1.0
**Date:** 2026-03-23
**Status:** Approved

---

## 1. Overview

**Gossip** is a multi-threaded, asynchronous TCP log-aggregation server written in Rust. It receives structured plaintext log lines from multiple concurrent clients, parses them into a typed in-memory representation, batches them, and forwards them to one or more pluggable output targets. The system is designed for high throughput, container deployment, and serves as both a learning project and a portfolio piece demonstrating idiomatic Rust systems programming.

---

## 2. Goals

| Goal | Description |
|------|-------------|
| Learning | Practice Tokio async runtime, Arc/Mutex shared state, MPSC channels, backpressure, zero-copy parsing, and graceful shutdown. |
| Portfolio | Demonstrate senior-level Rust: trait-based design, structured logging, Docker packaging, and observable production-like behavior. |
| Performance | Handle stress-test levels of throughput (100+ clients, maximize msg/sec on available hardware). |

---

## 3. Non-Goals

- Multi-line log entry parsing (planned future feature — see Section 10).
- Persistent storage beyond file append / rotation.
- Authentication or TLS for incoming connections.
- A web UI or log query interface.

---

## 4. Log Format

### 4.1 Accepted Input (Single-Line)

Each TCP message is a newline-delimited log line conforming to:

```
<ISO8601_TIMESTAMP> <LEVEL> [<SERVICE>] <MESSAGE>\n
```

**Examples:**

```
2026-03-23T14:45:01Z INFO [auth_service] User login successful: id=9928
2026-03-23T14:45:05Z WARN [db_pool] Connection latency exceeding 50ms
2026-03-23T14:45:10Z ERROR [api_gateway] 500 Internal Server Error on /v1/upload
```

### 4.2 Parsed Representation

Each line is parsed into a typed struct:

```
LogEntry {
    timestamp: DateTime<Utc>,   // parsed from ISO8601
    level:     LogLevel,        // INFO | WARN | ERROR | DEBUG | TRACE
    service:   &str,            // zero-copy slice into the input buffer
    message:   &str,            // zero-copy slice into the input buffer
}
```

### 4.3 Malformed Lines

Lines that do not match the expected format are **not dropped silently**. The server emits a `WARN`-level internal log (via `tracing`) and skips the line.

---

## 5. Architecture

```
TCP Clients
    │
    ▼ (tokio::net::TcpListener)
┌─────────────────────────────┐
│      Connection Tasks        │  ← one tokio::spawn per client
│  parse → send to channel     │
│  (blocks on full channel     │
│   — backpressure to client)  │
└──────────────┬──────────────┘
               │  tokio::sync::mpsc (bounded)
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

### 5.1 Shared State (Arc)

A `Registry` struct protected by `Arc<RwLock<_>>` holds:
- Map of active connection IDs → remote address
- Atomic counter: total bytes received
- Atomic counter: total messages processed

---

## 6. Core Components

### 6.1 TCP Listener (Async/Tokio)

- Bind address and port configured via environment variable.
- Each accepted connection spawns a `tokio::task`.
- Tasks read from the TCP stream line-by-line into a reusable buffer.

### 6.2 Zero-Copy Parser

- Uses `nom` or `&str` slicing — **no new `String` allocation per log line**.
- Returns lifetime-bound `LogEntry<'_>` borrowing from the read buffer.
- Owned `LogEntry` is produced only when the entry is sent into the channel.

### 6.3 Bounded MPSC Channel (Backpressure)

- Channel capacity configured via environment variable (default: `1024`).
- When the channel is full, `send` on the connection task **awaits** (blocks the task).
- This propagates TCP backpressure naturally: the client's `write` will stall.
- No messages are dropped due to a full channel.

### 6.4 Writer Task (Batching)

Batching flushes when **either** condition is met first:

| Condition | Default | Env Var |
|-----------|---------|---------|
| Batch size | 100 messages | `BATCH_SIZE` |
| Flush interval | 500 ms | `FLUSH_INTERVAL_MS` |

### 6.5 LogProcessor Trait

```rust
trait LogProcessor: Send + Sync {
    fn process_batch(&self, batch: &[LogEntry]) -> Result<()>;
    fn name(&self) -> &str;
}
```

Implementations:

| Type | Behavior |
|------|----------|
| `ConsoleLogger` | Writes formatted lines to stdout |
| `FileLogger` | Appends to a rotating log file |

Both are active simultaneously; all batches are dispatched to all registered processors.

### 6.6 FileLogger — Rotation

- Rotation trigger: file size exceeds threshold (default: `10 MB`).
- Env var: `LOG_FILE_MAX_BYTES`.
- Rotation naming: `gossip.log` → `gossip.log.1`, `gossip.log.2`, …
- Output directory: configured via `LOG_OUTPUT_DIR` (default: `./logs`).

### 6.7 Graceful Shutdown

1. `tokio::signal::ctrl_c()` future resolves.
2. Listener stops accepting new connections.
3. All connection tasks are signalled to stop reading (via a `CancellationToken`).
4. The MPSC channel sender halves are dropped; the Writer task drains the channel to zero.
5. All `LogProcessor` implementations flush any remaining buffered data.
6. A final summary is printed to stdout:
   ```
   [gossip] Shutdown complete.
   Total connections served : 312
   Total messages processed : 1_482_901
   Total bytes received     : 214_783_102
   ```

---

## 7. Observability

### 7.1 Structured Internal Logging

The server uses the `tracing` crate with `tracing-subscriber` in JSON format — suitable for container log collectors (e.g., Fluent Bit, Datadog agent).

### 7.2 Metrics Endpoint

A minimal HTTP server (using `axum` or `hyper`) exposes:

```
GET /metrics
```

Response (plaintext, Prometheus-compatible):

```
gossip_connections_active 12
gossip_messages_total 1482901
gossip_bytes_total 214783102
gossip_channel_queue_depth 47
```

- Metrics HTTP port: `METRICS_PORT` (default: `9090`).
- Updated atomically on each event; no locking on the hot path.

---

## 8. Configuration (Environment Variables)

| Variable | Default | Description |
|----------|---------|-------------|
| `LISTEN_ADDR` | `0.0.0.0:4000` | TCP bind address |
| `CHANNEL_CAPACITY` | `1024` | MPSC channel buffer depth |
| `BATCH_SIZE` | `100` | Messages per flush |
| `FLUSH_INTERVAL_MS` | `500` | Max ms between flushes |
| `LOG_OUTPUT_DIR` | `./logs` | Directory for FileLogger output |
| `LOG_FILE_MAX_BYTES` | `10485760` | Rotation threshold (10 MB) |
| `METRICS_PORT` | `9090` | HTTP metrics endpoint port |

---

## 9. Deployment

### 9.1 Dockerfile

- Multi-stage build: `rust:alpine` builder → minimal `alpine` runtime image.
- Exposes ports `4000` (TCP log ingestion) and `9090` (metrics).
- `ENTRYPOINT` runs the compiled binary.

### 9.2 docker-compose.yml

Services:

| Service | Description |
|---------|-------------|
| `gossip` | The Rust log aggregator server |
| `mock-client` | Python script that spawns N threads, each opening a TCP connection and sending log lines at configurable rate |

The Python mock client accepts env vars for: target host/port, number of clients, messages per second per client, and duration.

---

## 10. Testing

### 10.1 Unit Tests

Modules with required unit test coverage:

| Module | Tests |
|--------|-------|
| `parser` | Valid line → correct `LogEntry` fields; malformed lines → `Err`; edge cases (missing service, extra spaces) |
| `file_logger` | Rotation triggers at correct byte threshold; files are renamed correctly |
| `batcher` | Size trigger fires at N messages; time trigger fires after interval with fewer than N messages |

Tests live in `#[cfg(test)]` blocks within each module (standard Rust convention).

---

## 11. Planned Future Features

### 11.1 Multi-Line Log Entry Support

The parser interface is designed to be extended for multi-line entries (e.g., stack traces) without a rewrite. A future `MultiLineParser` will:

- Detect a continuation block using a configurable delimiter (e.g., `--- END TRACE ---`).
- Buffer partial entries per connection until the terminator is seen.
- Emit a single `LogEntry` with a `stack_trace: Option<String>` field.

**No implementation in v1.0.** The `LogEntry` struct will include a `#[allow(dead_code)] stack_trace: Option<String>` placeholder to signal intent.

---

## 12. Crate Dependencies (Planned)

| Crate | Purpose |
|-------|---------|
| `tokio` | Async runtime, TCP, timers, signals |
| `nom` | Zero-copy log line parsing |
| `tracing` + `tracing-subscriber` | Structured internal logging (JSON) |
| `axum` | Metrics HTTP endpoint |
| `chrono` | Timestamp parsing |
| `arc-swap` (optional) | Lock-free registry reads |

---

## 13. Milestones

| # | Milestone | Deliverable |
|---|-----------|-------------|
| 1 | Skeleton | `main.rs` with Tokio listener, single echo task |
| 2 | Parser | `nom`-based parser + unit tests |
| 3 | Pipeline | MPSC channel + Writer task + batching |
| 4 | Outputs | `LogProcessor` trait + `ConsoleLogger` + `FileLogger` with rotation |
| 5 | Backpressure | Bounded channel, connection task blocking |
| 6 | Observability | `tracing` JSON + `/metrics` endpoint |
| 7 | Shutdown | `CancellationToken` graceful drain + summary |
| 8 | Container | `Dockerfile` + `docker-compose.yml` + Python mock client |

---

*End of PRD v1.0*
