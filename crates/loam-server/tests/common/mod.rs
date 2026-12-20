//! Shared setup: an instance on a free local port.

#![allow(
    dead_code,
    clippy::expect_used,
    reason = "test setup fails loudly; each test file uses some helpers"
)]

use loam_config::Config;
use loam_server::Instance;

/// Starts an instance on 127.0.0.1 with a free port and the given TOML
/// on top of the defaults.
pub async fn start(toml: &str) -> Instance {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!("bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\n{toml}");
    let config = Config::from_toml(&text).expect("test config is valid");
    Instance::start(&config).await.expect("instance starts")
}

pub mod logs;
pub mod natives;
pub mod plugins;
pub mod worlds;
