//! The config file: defaults, overrides, and clear errors.

use orewyn::config::{Compression, Config, ConfigFile, KEYS, Mode, default_file_text};

#[test]
fn defaults_are_valid_and_vanilla_like() {
    let c = Config::default();
    assert_eq!(c.bind.port(), 25565);
    assert_eq!(c.mode, Mode::Online);
    assert_eq!(c.compression, Compression::Threshold(256));
}

#[test]
fn an_empty_file_gives_the_defaults() {
    assert_eq!(Config::from_toml("").unwrap(), Config::default());
}

#[test]
fn keys_override_defaults() {
    let c = Config::from_toml(
        "port = 25570\nonline-mode = false\ncompression-threshold = -1\nmotd = \"hi\"",
    )
    .unwrap();
    assert_eq!(c.bind.port(), 25570);
    assert_eq!(c.mode, Mode::Offline);
    assert_eq!(c.compression, Compression::Off);
    assert_eq!(c.motd, "hi");
}

#[test]
fn unknown_keys_are_refused() {
    let err = Config::from_toml("prot = 1").unwrap_err().to_string();
    assert!(err.contains("prot"), "{err}");
}

#[test]
fn bad_values_name_their_key() {
    for (text, key) in [
        ("bind = \"nowhere\"", "bind"),
        ("compression-threshold = -5", "compression-threshold"),
        ("max-connections = 0", "max-connections"),
    ] {
        let err = Config::from_toml(text).unwrap_err().to_string();
        assert!(err.contains(key), "{text}: {err}");
    }
}

fn flatten(prefix: &str, table: &toml::Table, out: &mut Vec<String>) {
    for (k, v) in table {
        let name = if prefix.is_empty() {
            k.clone()
        } else {
            format!("{prefix}.{k}")
        };
        // An empty table is a key of its own: a map with no entry yet.
        match v.as_table().filter(|t| !t.is_empty()) {
            Some(t) => flatten(&name, t, out),
            None => out.push(name),
        }
    }
}

#[test]
fn every_key_is_documented() {
    let file = toml::to_string(&ConfigFile::default()).unwrap();
    let table: toml::Table = file.parse().unwrap();
    let mut actual = Vec::new();
    flatten("", &table, &mut actual);
    let documented: Vec<&str> = KEYS.iter().copied().flatten().map(|k| k.name).collect();
    assert_eq!(documented.len(), actual.len(), "{documented:?} {actual:?}");
    for key in actual {
        assert!(
            documented.contains(&key.as_str()),
            "{key} has no entry in KEYS"
        );
    }
}

#[test]
fn plugin_keys_are_toggles_or_tables_with_approvals() {
    let c = Config::from_toml(
        r#"
[plugins]
dir = "mods"
"test:status" = true
"test:status/frames" = false
[plugins."a:b"]
enabled = false
permissions.approved = ["host:players/read"]
"#,
    )
    .unwrap();
    assert_eq!(c.plugins.dir.to_str(), Some("mods"));
    assert!(c.plugins.toggles["test:status"]);
    assert!(!c.plugins.toggles["test:status/frames"]);
    assert!(!c.plugins.toggles["a:b"]);
    assert!(c.plugins.approved["a:b"].contains("host:players/read"));
}

#[test]
fn the_hard_deadline_must_be_under_half_a_tick() {
    let err = Config::from_toml("[plugin-limits]\nhard-deadline-ms = 25").unwrap_err();
    assert!(
        err.to_string().contains("plugin-limits.hard-deadline-ms"),
        "{err}"
    );
    assert!(Config::from_toml("[plugin-limits]\nhard-deadline-ms = 24").is_ok());
    let err = Config::from_toml("[plugin-limits]\nsoft-deadline-ms = 30").unwrap_err();
    assert!(err.to_string().contains("soft-deadline-ms"), "{err}");
}

#[test]
fn a_missing_file_is_created_with_the_defaults() {
    let dir = std::env::temp_dir().join(format!("orewyn-config-{}", std::process::id()));
    let path = dir.join("orewyn.toml");
    let _ = std::fs::remove_dir_all(&dir);
    let (config, created) = Config::load_or_create(&path).unwrap();
    assert!(created);
    assert_eq!(config.source.as_deref(), Some(path.as_path()));
    assert_eq!(
        Config {
            source: None,
            ..config
        },
        Config::default()
    );
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("# Message of the day"), "{text}");
    assert_eq!(Config::from_toml(&text).unwrap(), Config::default());
    // A second start reads the file it made.
    let (_, created) = Config::load_or_create(&path).unwrap();
    assert!(!created);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn no_worlds_table_gives_one_world() {
    let c = Config::from_toml("").unwrap();
    assert_eq!(c.worlds.default, "orewyn:world");
    assert_eq!(c.worlds.worlds.len(), 1);
    assert_eq!(c.worlds.worlds[0].spawn, (0.5, 64.0, 0.5));
}

#[test]
fn worlds_come_in_id_order_with_a_default() {
    let c = Config::from_toml(
        "[worlds]\ndefault = \"orewyn:lobby\"\nmax = 8\n[worlds.\"orewyn:lobby\"]\nspawn = [1.0, 70.0, 2.0]\n[worlds.\"orewyn:arena\"]\nspawn = [0.5, 100.0, 0.5]\n",
    )
    .unwrap();
    let ids: Vec<&str> = c.worlds.worlds.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, ["orewyn:arena", "orewyn:lobby"]);
    assert_eq!(c.worlds.max, 8);
    assert_eq!(c.worlds.worlds[1].spawn, (1.0, 70.0, 2.0));
}

fn worlds_error(body: &str) -> String {
    Config::from_toml(body)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default()
}

#[test]
fn bad_worlds_are_refused_with_a_reason() {
    assert!(worlds_error("[worlds.\"minecraft:the_end\"]\n").contains("reserved"));
    assert!(worlds_error("[worlds.\"nope\"]\n").contains("not a world ID"));
    assert!(worlds_error("[worlds]\ndefault = \"a:b\"\n[worlds.\"a:c\"]\n").contains("default"));
    assert!(
        worlds_error("[worlds]\nmax = 1\n[worlds.\"a:b\"]\n[worlds.\"a:c\"]\n").contains("max")
    );
}

#[test]
fn worlds_of_a_plugin_are_read() {
    let c = Config::from_toml(
        "[plugins.\"acme:bedwars\"]\nworlds = [\"orewyn:arena\", \"acme:match-*\"]\n",
    )
    .unwrap();
    assert_eq!(
        c.plugins.worlds["acme:bedwars"],
        ["orewyn:arena", "acme:match-*"]
    );
}

#[test]
fn a_key_of_world_or_region_scope_is_refused_and_says_to_delete_it() {
    for text in [
        "[plugins.\"acme:bedwars\"]\nscope = \"world\"\n",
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
fn plugin_permissions_are_approved_by_default() {
    let c = Config::from_toml("").unwrap();
    assert!(c.plugins.approve_all);
    let off = Config::from_toml("[plugins]\napprove-all-permissions = false\n").unwrap();
    assert!(!off.plugins.approve_all);
    assert!(default_file_text().contains("approve-all-permissions = true"));
}

#[test]
fn the_reload_defaults_are_the_documented_ones() {
    let c = Config::default();
    assert!(c.reload.enabled);
    assert_eq!(c.reload.poll, std::time::Duration::from_secs(1));
    assert_eq!(c.reload.debounce, std::time::Duration::from_millis(500));
    assert_eq!(c.reload.budget, std::time::Duration::from_millis(25));
    assert_eq!(c.reload.save_interval_ticks, 100);
    assert_eq!(c.reload.state_max_bytes, 16 << 20);
    assert_eq!(
        c.plugins.cache_dir,
        std::path::PathBuf::from("cache/plugins")
    );
}

#[test]
fn a_reload_budget_of_a_whole_tick_is_refused() {
    let e = Config::from_toml("[plugin-reload]\nbudget-ms = 50\n").unwrap_err();
    assert!(e.to_string().contains("plugin-reload.budget-ms"), "{e}");
    assert!(Config::from_toml("[plugin-reload]\nbudget-ms = 49\n").is_ok());
}

#[test]
fn a_save_interval_of_zero_is_refused() {
    let e = Config::from_toml("[plugin-reload]\nsave-interval-ticks = 0\n").unwrap_err();
    assert!(
        e.to_string().contains("plugin-reload.save-interval-ticks"),
        "{e}"
    );
}

#[test]
fn forwarding_is_off_unless_the_mode_says_velocity() {
    use orewyn::config::Forwarding;

    let off = Config::from_toml("").unwrap();
    assert_eq!(off.forwarding, Forwarding::None);
    let on = Config::from_toml("[forwarding]\nmode = \"velocity\"\n").unwrap();
    assert_eq!(
        on.forwarding,
        Forwarding::Velocity {
            secret_file: "forwarding.secret".into()
        }
    );
    assert!(Config::from_toml("[forwarding]\nmode = \"velocity\"\nsecret-file = \"\"\n").is_err());
    assert!(Config::from_toml("[forwarding]\nmode = \"bungeecord\"\n").is_err());
}
