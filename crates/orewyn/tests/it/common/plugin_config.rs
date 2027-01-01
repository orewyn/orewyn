//! The config of an instance with test plugins, and the deadlines of its calls.

use std::path::Path;
use std::time::Duration;

use orewyn::config::Config;

use super::plugins::Dir;

/// The hard deadline of a plugin call in a test, as in the plugin test harness: it is wall-clock
/// time, so a busy machine turns a long call into a trap at the 20 ms of an instance.
pub const HARD_DEADLINE: Duration = Duration::from_millis(250);

/// When [`HANG_TRAP`] traps a plugin that never returns: before the tick gives its call up.
pub const HANG_DEADLINE: Duration = Duration::from_millis(200);

/// Config lines for a test that hangs a plugin, to put after its top-level keys. No other test
/// traps that early: on a busy machine a call that returns takes longer than [`HANG_DEADLINE`].
pub const HANG_TRAP: &str = "[plugin-limits]\nhang-deadline-ms = 200\n";

/// The config for an instance with plugins from `dir`, with [`HARD_DEADLINE`] unless `extra` sets one.
pub fn config(dir: &Dir, extra: &str) -> Config {
    parsed(&config_text(dir, extra))
}

/// [`config`] of a text that a test made from [`config_text`].
pub fn parsed(text: &str) -> Config {
    let config = Config::from_toml(text).expect("test config is valid");
    in_test(config, text)
}

/// [`config`] of a config file, for a test whose instance reads that file again.
pub fn load(file: &Path) -> Config {
    let config = Config::load(file).expect("test config is valid");
    in_test(config, &std::fs::read_to_string(file).unwrap())
}

/// A config file cannot state [`HARD_DEADLINE`], so it is set here. The hang deadline stays: a
/// test of a plugin that hangs sets it.
fn in_test(config: Config, text: &str) -> Config {
    let mut config = super::clock::fast(config);
    if !text.contains("hard-deadline-ms") {
        config.plugin_limits.hard_deadline = HARD_DEADLINE;
    }
    config
}

/// Lets every call of `config` run for 10 s, longer than a config file allows, for a test that
/// is not about deadlines. Both are wall-clock time.
pub fn patient(config: &mut Config) {
    config.plugin_limits = config.plugin_limits.raised(Some(10_000), None);
}

/// The TOML text of [`config`]. A test that runs in this process reads it with [`config`],
/// [`parsed`] or [`load`], never with [`Config`] itself.
pub fn config_text(dir: &Dir, extra: &str) -> String {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let cache = dir.cache.as_ref().map_or_else(
        || "cache-dir = \"\"\n".to_owned(),
        |c| format!("cache-dir = {:?}\n", c.display().to_string()),
    );
    // The default world is vanilla; these tests want the void unless they name a world.
    let void = if extra.contains("[worlds.\"") {
        ""
    } else {
        "\n[worlds.\"orewyn:world\"]\n"
    };
    // A test with a stand-in for Mojang's services runs in online mode.
    let offline = if extra.contains("services-discovery-url") {
        ""
    } else {
        "online-mode = false\n"
    };
    let (extra, stock) = super::setups::restocked(extra, dir);
    format!(
        "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\n{offline}\
         {extra}\n[plugins]\napprove-all-permissions = false\ndir = {:?}\n{cache}{}{stock}{void}",
        dir.path.display().to_string(),
        dir.plugin_tables()
    )
}
