//! Any bytes as a WebAssembly package: the section reader never panics.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = orewyn_plugin::manifests_from_wasm(data);
});
