//! The frames of a connection: a threshold, a limit and then any bytes.
#![no_main]

use bytes::BytesMut;
use libfuzzer_sys::fuzz_target;
use orewyn::net::MAX_FRAME;
use orewyn::net::frame::decode_within;

fuzz_target!(|data: &[u8]| {
    let [compressed, threshold, short, rest @ ..] = data else {
        return;
    };
    let threshold = (compressed % 2 == 1).then_some(usize::from(*threshold));
    let max = if short % 2 == 1 { 8192 } else { MAX_FRAME };
    let mut buf = BytesMut::from(rest);
    while let Ok(Some(_)) = decode_within(&mut buf, threshold, max) {}
});
