//! One sidecar `events.toml`: any text parses or fails with an error, never panics.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let _ = orewyn::plugin::parse_sidecar(text);
});
