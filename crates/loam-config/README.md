# loam-config

Purpose: parse the TOML config file into typed, validated settings, with vanilla-like defaults.

Public API:

- `Config::load(path)`, `Config::from_toml(text)` and `Config::default()`.
- `KEYS`: the documented list of keys, used by `cargo xtask docs`.
- `ConfigError`.

Must not depend on: other Loam crates, or any Java packet type.
