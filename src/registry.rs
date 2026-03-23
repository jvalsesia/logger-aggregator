use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::RwLock;

/// Tracks active connections and global byte/message counters.
pub struct Registry {
    /// Map of connection ID → remote address.
    connections: RwLock<HashMap<u64, SocketAddr>>,
    next_id: AtomicU64,
    pub bytes_received: AtomicU64,
    pub messages_processed: AtomicU64,
}

impl Registry {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            connections: RwLock::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            bytes_received: AtomicU64::new(0),
            messages_processed: AtomicU64::new(0),
        })
    }

    /// Register a new connection; returns its assigned ID.
    pub async fn add(&self, addr: SocketAddr) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.connections.write().await.insert(id, addr);
        id
    }

    /// Remove a connection by ID.
    pub async fn remove(&self, id: u64) {
        self.connections.write().await.remove(&id);
    }

    /// Number of currently active connections.
    pub async fn active_count(&self) -> usize {
        self.connections.read().await.len()
    }

    pub fn add_bytes(&self, n: u64) {
        self.bytes_received.fetch_add(n, Ordering::Relaxed);
    }

    pub fn add_messages(&self, n: u64) {
        self.messages_processed.fetch_add(n, Ordering::Relaxed);
    }
}
