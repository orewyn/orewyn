//! A template folder for tests: a flat world that an instance saved.

use std::path::Path;
use std::time::Duration;

use loam_server::{Instance, WorldProviders};

use super::flat::flat;
use super::worlds::join;

pub const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");

/// A template folder: a flat world that the instance saved.
pub async fn make_template(path: &Path) {
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {DATA:?}\n\
         [worlds]\nview-distance = 2\n[worlds.\"loam:world\"]\n\
         generator = \"test:flat\"\nstorage = \"vanilla:anvil\"\npath = '{}'\n",
        path.display()
    );
    let config = loam_config::Config::from_toml(&text).unwrap();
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
