//! The configs of the game instances and proxies of a test cluster.

#![allow(clippy::unwrap_used, reason = "tests")]

use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};

use crate::common;

/// The config of [`start_game_on`].
pub(super) fn game_config(
    listen: &str,
    dir: &std::path::Path,
    name: &str,
    extra: &str,
    cluster: &str,
    world: &str,
) -> Config {
    let certificates = dir.display();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let cache = common::user_cache();
    Config::from_toml(&format!(
        "data-dir = {data:?}\nuser-cache-file = {cache:?}\n{extra}mode = \"game\"\n[cluster]\nname = \"{name}\"\n\
         certificates = '{certificates}'\nlisten = \"{listen}\"\n{cluster}[worlds]\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\n{world}"
    ))
    .unwrap()
}

/// A game instance of `config`, with the flat world generator of the tests.
pub(super) async fn start_instance(config: &Config) -> Instance {
    let providers = WorldProviders::default().generator("test:flat", common::flat::flat());
    Instance::start_full(config, Vec::new(), None, &providers)
        .await
        .unwrap()
}

/// The config of [`proxy_in_cluster`].
pub(super) fn proxy_config(
    dir: &std::path::Path,
    name: &str,
    games: &str,
    extra: &str,
    cluster: &str,
) -> Config {
    let certificates = dir.display();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    Config::from_toml(&format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n{extra}mode = \"proxy\"\n\
         [cluster]\nname = \"{name}\"\ncertificates = '{certificates}'\n{cluster}[cluster.games]\n{games}"
    ))
    .unwrap()
}
