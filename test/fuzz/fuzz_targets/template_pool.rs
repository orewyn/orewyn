//! A template pool or a template of a data pack, as a jigsaw block reads it: any text.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::instance::fuzz::jigsaw_pack_file;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        jigsaw_pack_file(text);
    }
});
