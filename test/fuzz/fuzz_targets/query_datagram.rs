//! A datagram of the Query protocol: no panic on any bytes.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::net::query;

fuzz_target!(|data: &[u8]| {
    let _ = query::parse(data);
});
