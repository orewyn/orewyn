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
    patient(Config::from_toml(&format!(
        "data-dir = {data:?}\nuser-cache-file = {cache:?}\n{extra}mode = \"game\"\n[cluster]\nname = \"{name}\"\n\
         certificates = '{certificates}'\nlisten = \"{listen}\"\n{cluster}[worlds]\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\n{world}"
    )))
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
    patient(Config::from_toml(&format!(
        "bind = \"127.0.0.1\"\nport = 0\n{offline}data-dir = {data:?}\n{extra}mode = \"proxy\"\n\
         [cluster]\nname = \"{name}\"\ncertificates = '{certificates}'\n{cluster}[cluster.games]\n{games}"
    )))
}

/// A test of a cluster is not about deadlines, and on a busy machine a call that misses
/// the 20 ms of an instance may never run: a player then moves without their cookies.
fn patient(config: Result<Config, impl std::fmt::Debug>) -> Config {
    let mut config = config.unwrap();
    common::plugins::patient(&mut config);
    config
}

#[test]
fn a_busy_machine_does_not_skip_the_plugins_of_a_test_cluster() {
    let dir = std::path::Path::new("certificates");
    let game = game_config("127.0.0.1:0", dir, "game-1", "", "", "");
    let proxy = proxy_config(dir, "proxy-1", "game-1 = \"127.0.0.1:1\"\n", "", "");
    for config in [game, proxy] {
        let limit = config.plugin_limits.hard_deadline;
        assert!(limit >= common::plugins::HARD_DEADLINE, "{limit:?}");
    }
}
