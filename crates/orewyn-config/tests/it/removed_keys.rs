//! Keys that limited a plugin to part of an instance: a file that still has one is told to
//! delete it.

use orewyn_config::Config;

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

#[test]
fn the_crafting_switch_is_refused_and_names_the_plugin_to_install() {
    for text in [
        "[plugins]\n\"vanilla:crafting\" = false\n",
        "[plugins.\"vanilla:crafting\"]\nenabled = true\n",
    ] {
        let why = Config::from_toml(text).unwrap_err().to_string();
        assert!(
            why.contains("install the plugin `fallow:crafting`"),
            "{text}: {why}"
        );
    }
}

#[test]
fn the_fire_switch_is_refused_and_names_the_plugin_to_install() {
    for text in [
        "[plugins]\n\"vanilla:fire\" = false\n",
        "[plugins.\"vanilla:fire\"]\nenabled = true\n",
    ] {
        let why = Config::from_toml(text).unwrap_err().to_string();
        assert!(
            why.contains("install the plugin `fallow:fire`"),
            "{text}: {why}"
        );
    }
}

#[test]
fn each_survival_switch_is_refused_and_names_the_plugin_to_install() {
    for (part, plugin) in [
        ("hunger", "hunger"),
        ("daylight", "daylight"),
        ("sleep", "daylight"),
        ("advancements", "advancements"),
        ("statistics", "statistics"),
        ("recipe-book", "recipe-book"),
        ("portals", "portals"),
        ("loot", "loot"),
        ("fishing", "fishing"),
        ("growth", "growth"),
        ("copper", "copper"),
    ] {
        let text = format!("[plugins]\n\"vanilla:{part}\" = false\n");
        let why = Config::from_toml(&text).unwrap_err().to_string();
        assert!(
            why.contains(&format!("install the plugin `fallow:{plugin}`")),
            "{text}: {why}"
        );
    }
}
