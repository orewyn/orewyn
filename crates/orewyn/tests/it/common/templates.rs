//! A template for tests: a flat world that an instance saved.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::TestClient;

use super::flat::{Flat, flat, registry};
use super::worlds::join;

pub const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");

/// A storage that templates are read from.
#[derive(Clone, Copy)]
pub struct Format {
    pub storage: &'static str,
    /// The file or folder name of a stored world.
    pub name: &'static str,
}

pub const ANVIL: Format = Format {
    storage: "vanilla:anvil",
    name: "arena",
};

pub const POLAR: Format = Format {
    storage: "polar:storage",
    name: "arena.polar",
};

pub const SLIME: Format = Format {
    storage: "slime:storage",
    name: "arena.slime",
};

/// A template at `path`: a flat world that the instance saved.
pub async fn make_template(format: Format, path: &Path) {
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {DATA:?}\n\
         [worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
         generator = \"test:flat\"\nstorage = \"{}\"\npath = '{}'\n",
        format.storage,
        path.display()
    );
    let config = orewyn::config::Config::from_toml(&text).unwrap();
    let providers = WorldProviders::default().generator("test:flat", flat());
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap();
    let (mut client, _) = join(&instance, "Maker").await;
    assert!(
        client
            .wait_for_chunks(25, Duration::from_secs(30))
            .await
            .unwrap()
    );
    drop(client);
    instance.shutdown().await;
}

/// A flat generator unlike the one of the templates: its bedrock and stone are swapped.
pub fn other() -> Arc<Flat> {
    let f = flat();
    Arc::new(Flat {
        bedrock: f.stone,
        stone: f.bedrock,
        glowstone: f.glowstone,
    })
}

/// Reads until the client sees `state` at `at`, or fails.
pub async fn expect(client: &mut TestClient, at: [i32; 3], state: &str) {
    let want = registry().state_id(state, &[]);
    let [x, y, z] = at;
    let until = tokio::time::Instant::now() + Duration::from_secs(20);
    while client.block_at(x, y, z) != want {
        assert!(
            tokio::time::Instant::now() < until,
            "{at:?} is {:?}, not {state}: {:#?}",
            client.block_at(x, y, z),
            crate::common::logs::lines()
        );
        let _ = client.next_seen(Duration::from_millis(100)).await.unwrap();
    }
}
