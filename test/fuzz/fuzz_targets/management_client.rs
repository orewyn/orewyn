//! A management client: its handshake, and the parameters of each method it calls. Any
//! input is accepted or refused, never a panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::instance::fuzz::{management_call, management_handshake, management_message};

fuzz_target!(|input: (usize, &str, &str, bool)| {
    let (method, text, headers, locked) = input;
    management_handshake(text, headers, locked);
    management_handshake("/", headers, locked);
    management_message(text);
    management_call(method, text);
});
