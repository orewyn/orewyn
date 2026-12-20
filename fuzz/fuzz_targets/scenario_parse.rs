//! Scenario and behaviour files: bad text is an error, never a panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use loam_bench::{Behaviour, Scenario};

fuzz_target!(|text: &str| {
    let _ = Scenario::parse(text);
    let _ = Behaviour::parse(text);
});
