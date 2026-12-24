//! A message of a management client: any text.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::net::jsonrpc::read;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = read(text);
    }
});
