//! An answer of the session, discovery and profile services: any text.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::net::auth::session::read_answers;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        read_answers(text);
    }
});
