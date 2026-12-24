//! Scenario and behaviour files: bad text is an error, never a panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::tools::bench::{Behaviour, Scenario};

fuzz_target!(|text: &str| {
    let _ = Scenario::parse(text);
    let _ = Behaviour::parse(text);
});
