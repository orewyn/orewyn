//! The configs of the game instances and proxies of a test cluster.

use orewyn::config::Config;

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
    // A test with a stand-in for Mojang's services runs in online mode.
    let offline = if extra.contains("services-discovery-url") {
        ""
    } else {
        "online-mode = false\n"
    };
    Config::from_toml(&format!(
        "bind = \"127.0.0.1\"\nport = 0\n{offline}data-dir = {data:?}\n{extra}mode = \"proxy\"\n\
         [cluster]\nname = \"{name}\"\ncertificates = '{certificates}'\n{cluster}[cluster.games]\n{games}"
    ))
    .unwrap()
}
