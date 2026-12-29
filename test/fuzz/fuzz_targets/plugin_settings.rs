//! A settings file of a plugin's folder: any text parses or fails with an error,
//! never panics.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let _ = orewyn::config::plugin_values("config.json", text);
    let _ = orewyn::config::plugin_values("config.yml", text);
    let _ = orewyn::config::plugin_values("config.toml", text);
});
