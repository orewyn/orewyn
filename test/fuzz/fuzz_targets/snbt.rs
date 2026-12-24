//! NBT as text, which a command takes from its sender: bad text is an error, never a panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::protocol::{Nbt, snbt};

fuzz_target!(|text: &str| {
    if let Ok(compound) = snbt::parse(text) {
        let _ = snbt::write(&Nbt::Compound(compound));
    }
});
