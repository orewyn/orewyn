//! The PROXY protocol header: no panic on any bytes, and a reader that gives
//! what each step asks for moves forward and ends.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::net::proxy_protocol::{Header, parse};

fuzz_target!(|data: &[u8]| {
    let _ = parse(data);
    let mut have = 0;
    while let Some(Ok(Header::Need(length))) = data.get(..have).map(parse) {
        assert!(length > have);
        have = length;
    }
});
