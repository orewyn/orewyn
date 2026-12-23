//! The bytes of an `orewyn:manifest` section, with `---` separators.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = orewyn_plugin::manifests_from_section(data);
});
