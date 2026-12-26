//! The `server.properties` import: any text gives a config or an error, never a panic.
#![no_main]

use std::path::Path;

use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let _ = orewyn::config::import(Path::new("/fuzz/server"), text);
});
