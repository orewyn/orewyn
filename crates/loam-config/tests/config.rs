//! The config file: defaults, overrides, and clear errors.

use loam_config::{Compression, Config, ConfigFile, KEYS, Mode};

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

#[test]
fn every_key_is_documented() {
    let file = toml::to_string(&ConfigFile::default()).unwrap();
    let table: toml::Table = file.parse().unwrap();
    let documented: Vec<&str> = KEYS.iter().map(|k| k.name).collect();
    let actual: Vec<&str> = table.keys().map(String::as_str).collect();
    assert_eq!(documented.len(), actual.len());
    for key in actual {
        assert!(documented.contains(&key), "{key} has no entry in KEYS");
    }
}

#[test]
fn a_missing_file_is_created_with_the_defaults() {
    let dir = std::env::temp_dir().join(format!("loam-config-{}", std::process::id()));
    let path = dir.join("loam.toml");
    let _ = std::fs::remove_dir_all(&dir);
    let (config, created) = Config::load_or_create(&path).unwrap();
    assert!(created);
    assert_eq!(config, Config::default());
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("# Message of the day"), "{text}");
    assert_eq!(Config::from_toml(&text).unwrap(), Config::default());
    // A second start reads the file it made.
    let (_, created) = Config::load_or_create(&path).unwrap();
    assert!(!created);
    std::fs::remove_dir_all(&dir).unwrap();
}
