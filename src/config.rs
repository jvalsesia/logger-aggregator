use std::env;

/// All server configuration loaded from environment variables at startup.
pub struct Config {
    /// TCP bind address for log ingestion (e.g. "0.0.0.0:4000")
    pub listen_addr: String,
    /// HTTP bind address for the /metrics endpoint (e.g. "0.0.0.0:9090")
    pub metrics_addr: String,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            listen_addr: env::var("LISTEN_ADDR")
                .unwrap_or_else(|_| "0.0.0.0:4000".to_string()),
            metrics_addr: format!(
                "0.0.0.0:{}",
                env::var("METRICS_PORT").unwrap_or_else(|_| "9090".to_string())
            ),
        }
    }
}
