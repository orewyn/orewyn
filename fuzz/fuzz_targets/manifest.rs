//! One manifest in TOML: any text parses or fails with an error, never panics.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let _ = loam_plugin::Manifest::parse(text);
});
