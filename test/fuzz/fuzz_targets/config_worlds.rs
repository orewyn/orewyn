//! A config file: any text parses or fails with an error, never panics. The
//! `[worlds]` table and the `scope` and `worlds` settings of plugins are in it.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let _ = orewyn::config::Config::from_toml(text);
});
