//! Keys that limited a plugin to part of an instance: a file that still has one is told to
//! delete it.

use orewyn::config::Config;

#[test]
fn a_key_of_world_or_region_scope_is_refused_and_says_to_delete_it() {
    for text in [
        "[plugins.\"acme:bedwars\"]\nscope = \"world\"\n",
        "[plugins.\"acme:bedwars\"]\nworlds = [\"orewyn:arena\", \"acme:match-*\"]\n",
        "[plugins]\npreset = \"performance\"\n",
        "[plugin-limits]\nmax-copies = 4\n",
        "[plugin-limits]\nbus-payload-bytes = 4\n",
        "[plugin-limits]\nbus-messages-per-tick = 4\n",
        "[tick]\nmax-call-rounds = 4\n",
    ] {
        let why = Config::from_toml(text).unwrap_err().to_string();
        assert!(
            why.contains("the plugin now runs once, so delete this key"),
            "{text}: {why}"
        );
    }
}
