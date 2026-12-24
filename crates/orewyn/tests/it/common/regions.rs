//! Setup for the tests of region scope: far-apart players, and region keys.

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test setup fails loudly; each test file uses some helpers"
)]

use orewyn::tools::testclient::{Seen, TestClient};

/// One world, small merge buffer and a short split delay so that tests are fast.
pub const REGIONS: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
    [regions]\nmerge-buffer-sections = 1\nsplit-delay-ticks = 20\n";

/// A config with `workers` tick workers.
pub fn with_workers(workers: u32) -> String {
    format!("{REGIONS}[tick]\nworkers = {workers}\n")
}

/// The scope lines for a region plugin.
pub const REGION_SCOPE: &str = "scope = \"region\"";

/// The messages among what a client saw.
pub fn texts(seen: &[Seen]) -> Vec<String> {
    seen.iter()
        .filter_map(|s| match s {
            Seen::Message(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

/// Moves the player to `x` blocks east of the spawn, in 64-block steps so
/// that the move is continuous.
pub async fn fly_to(client: &mut TestClient, x: f64) {
    client.move_to(x, 64.0, 0.5).await.unwrap();
}
