//! The messages that a proxy and a game instance read from each other. Any
//! bytes are an error or a value, never a panic.

#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::instance::protocol::{ToGame, ToProxy, decode};

fuzz_target!(|data: &[u8]| {
    let _ = decode::<ToGame>(data);
    let _ = decode::<ToProxy>(data);
});
