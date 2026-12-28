//! What the tests of the Nether and the End share: an instance over the vanilla data with the
//! flat test generator.

use crate::common::clock::count_ticks;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::TestClient;

pub fn config(worlds: &str) -> Config {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n[worlds]\nview-distance = 2\n{worlds}"
    );
    super::clock::fast(Config::from_toml(&text).expect("test config"))
}

pub fn providers() -> WorldProviders {
    WorldProviders::default().generator("test:flat", super::flat::flat())
}

pub async fn start(worlds: &str) -> Result<Instance, String> {
    Instance::start_full(&config(worlds), Vec::new(), None, &providers())
        .await
        .inspect(count_ticks)
        .map_err(|e| format!("{e:#}"))
}

pub async fn chunks(client: &mut TestClient) {
    let all = client
        .wait_for_chunks(25, Duration::from_mins(1))
        .await
        .unwrap();
    assert!(all, "got {:?}", client.chunk_positions());
}
