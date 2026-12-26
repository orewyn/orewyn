//! The processor lists of data packs: any text is a list or an error, never a panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::instance::fuzz::processor_list;

fuzz_target!(|text: &str| {
    let _ = processor_list(text);
});
