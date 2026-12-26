//! The answer of a server to the request of a plugin: any status, headers and body are
//! read or refused, never a panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::instance::fuzz::fetched_answer;

fuzz_target!(|input: (u16, &str, &[u8])| {
    let (status, headers, body) = input;
    fetched_answer(status, headers, body);
});
