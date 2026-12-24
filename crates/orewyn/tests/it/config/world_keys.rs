//! The keys of a world and the `[worlds]` limits.

use orewyn::config::Config;

fn worlds_error(body: &str) -> String {
    Config::from_toml(body)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default()
}

#[test]
fn a_world_names_its_generator_storage_lighting_seed_and_path() {
    let c = Config::from_toml(
        "[worlds]\nview-distance = 6\nsave-interval = 100\n[worlds.\"orewyn:world\"]\nseed = \"orewyn\"\ngenerator = \"vanilla:overworld\"\nstorage = \"vanilla:anvil\"\nlighting = \"vanilla:lighting\"\npath = \"worlds/world\"\n",
    )
    .expect("config");
    let w = &c.worlds.worlds[0];
    assert_eq!(w.generator.as_deref(), Some("vanilla:overworld"));
    assert_eq!(w.storage.as_deref(), Some("vanilla:anvil"));
    assert_eq!(w.lighting.as_deref(), Some("vanilla:lighting"));
    assert_eq!(
        (w.seed.as_str(), w.path.as_str()),
        ("orewyn", "worlds/world")
    );
    assert!(!w.spawn_set, "no spawn is set: the generator finds it");
    assert_eq!((c.worlds.view_distance, c.worlds.save_interval), (6, 100));
}

#[test]
fn old_configs_keep_their_void_worlds_and_the_new_defaults_apply() {
    let c =
        Config::from_toml("[worlds.\"orewyn:lobby\"]\nspawn = [1.0, 70.0, 2.0]\n").expect("config");
    let w = &c.worlds.worlds[0];
    assert_eq!(
        (w.generator.clone(), w.storage.clone(), w.lighting.clone()),
        (None, None, None)
    );
    assert!(w.spawn_set);
    assert_eq!(w.dimension, "minecraft:overworld");
    let s = &c.worlds;
    assert_eq!(
        (
            s.view_distance,
            s.save_interval,
            s.job_share,
            s.unload_delay
        ),
        (10, 6000, 50, 600)
    );
}

#[test]
fn bad_world_keys_are_refused_with_a_reason() {
    assert!(
        worlds_error("[worlds.\"a:b\"]\ntype = \"minecraft:the_moon\"\n")
            .contains("minecraft:the_end")
    );
    assert!(worlds_error("[worlds.\"a:b\"]\ngenerator = \"Not An Id\"\n").contains("generator"));
    assert!(worlds_error("[worlds.\"a:b\"]\nstorage = \"vanilla:anvil\"\n").contains("path"));
    assert!(worlds_error("[worlds]\nview-distance = 1\n").contains("view-distance"));
    assert!(worlds_error("[worlds]\nview-distance = 33\n").contains("view-distance"));
    assert!(worlds_error("[worlds]\njob-share = 0\n").contains("job-share"));
}

#[test]
fn a_config_with_no_world_gets_the_vanilla_world_and_an_empty_table_is_void() {
    let c = Config::from_toml("").expect("config");
    let w = &c.worlds.worlds[0];
    assert_eq!(w.id, "orewyn:world");
    assert_eq!(w.generator.as_deref(), Some("vanilla:overworld"));
    assert_eq!(w.storage.as_deref(), Some("vanilla:anvil"));
    assert_eq!(w.lighting.as_deref(), Some("vanilla:lighting"));
    assert_eq!(w.path, "worlds/world");
    assert!(!w.spawn_set, "the generator finds the spawn");

    let c = Config::from_toml("[worlds.\"orewyn:world\"]\n").expect("config");
    let w = &c.worlds.worlds[0];
    assert_eq!(
        (w.generator.clone(), w.storage.clone(), w.lighting.clone()),
        (None, None, None)
    );
}

#[test]
fn worlds_share_a_save_folder_only_when_their_dimension_types_differ() {
    let two = |second: &str| {
        format!(
            "[worlds]\ndefault = \"a:one\"\n\
             [worlds.\"a:one\"]\nstorage = \"vanilla:anvil\"\npath = \"worlds/world\"\n\
             [worlds.\"a:two\"]\nstorage = \"vanilla:anvil\"\npath = \"worlds/./world\"\ntype = \"{second}\"\n"
        )
    };
    assert!(Config::from_toml(&two("minecraft:the_nether")).is_ok());
    let error = worlds_error(&two("minecraft:overworld"));
    assert!(
        error.contains("a:one") && error.contains("a:two"),
        "{error}"
    );
}

#[test]
fn a_world_is_writable_unless_it_says_read_only() {
    let c = Config::from_toml("[worlds.\"a:b\"]\nread-only = true\n").expect("config");
    assert!(c.worlds.worlds[0].read_only);
    let c = Config::from_toml("[worlds.\"a:b\"]\n").expect("config");
    assert!(!c.worlds.worlds[0].read_only);
}

#[test]
fn worlds_that_share_a_save_agree_on_read_only() {
    let why = worlds_error(
        "[worlds]\ndefault = \"a:over\"\n\
         [worlds.\"a:over\"]\nstorage = \"vanilla:anvil\"\npath = \"w\"\n\
         [worlds.\"a:nether\"]\ntype = \"minecraft:the_nether\"\n\
         storage = \"vanilla:anvil\"\npath = \"w/\"\nread-only = true\n",
    );
    assert!(why.contains("both or neither"), "{why}");
}

#[test]
fn portal_links_stand_on_an_overworld_and_name_one_world_each() {
    let nether = "[worlds.\"a:n\"]\ntype = \"minecraft:the_nether\"\n";
    let overworld = |id: &str, links: &str| format!("[worlds.\"{id}\"]\n{links}\n");
    let config = |body: String| format!("[worlds]\ndefault = \"a:o\"\n{body}{nether}");

    let linked = Config::from_toml(&config(overworld("a:o", "nether = \"a:n\""))).expect("config");
    let w = linked.worlds.worlds.iter().find(|w| w.id == "a:o");
    assert_eq!(w.and_then(|w| w.nether.as_deref()), Some("a:n"));

    for (body, reason) in [
        (
            overworld("a:o", "nether = \"a:gone\""),
            "not a configured world",
        ),
        (overworld("a:o", "end = \"a:n\""), "minecraft:the_end"),
        (
            overworld("a:o", "nether = \"a:n\"") + &overworld("a:p", "nether = \"a:n\""),
            "both name",
        ),
        (
            overworld("a:o", "")
                + "[worlds.\"a:e\"]\ntype = \"minecraft:the_end\"\nnether = \"a:n\"\n",
            "only an overworld",
        ),
    ] {
        let error = worlds_error(&config(body));
        assert!(error.contains(reason), "{error}");
    }
}
