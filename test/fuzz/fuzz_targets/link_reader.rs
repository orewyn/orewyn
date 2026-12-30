//! What a link reads from a peer, frames, the handshake and tokens, and the
//! revocation list that it reads from its folder. Any bytes
//! are an error or a value, never a panic.

#![no_main]

use bytes::BytesMut;
use libfuzzer_sys::fuzz_target;
use orewyn::net::link::{RevocationList, frame, handshake, token};

fuzz_target!(|data: &[u8]| {
    let mut buf = BytesMut::from(data);
    while let Ok(Some(message)) = frame::decode(&mut buf, 64 * 1024) {
        let _ = handshake::decode_hello(&message);
        let _ = handshake::decode_reply(&message);
        let _ = token::parse(&message);
    }
    let _ = handshake::decode_hello(data);
    let _ = handshake::decode_reply(data);
    let _ = token::parse(data);
    let _ = RevocationList::from_pem(data, data);
});
