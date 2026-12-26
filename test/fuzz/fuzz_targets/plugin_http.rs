//! The HTTP listener of the plugins: any bytes of a client and any response of a plugin
//! are served or refused, never a panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::instance::fuzz::{http_request, plugin_response};

fuzz_target!(|input: (&[u8], u16, &str, bool)| {
    let (bytes, status, headers, local_only) = input;
    let _ = http_request(bytes, local_only);
    plugin_response(status, headers, bytes);
});
