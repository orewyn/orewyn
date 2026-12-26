//! A proxy's forwarding answer: no panic on any bytes, unsigned or signed.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::edge::forwarding::{self, ForwardingSecret};

fuzz_target!(|data: &[u8]| {
    let Some(secret) = ForwardingSecret::new("a fuzz secret") else {
        return;
    };
    let _ = forwarding::read(&secret, data);
    // Sign the input, so that the fields behind the signature are reached.
    if let Ok(player) = forwarding::read(&secret, &forwarding::sign(&secret, data)) {
        // What the reader accepts, the writer can send again.
        let again = forwarding::write(&secret, &player, &forwarding::request());
        assert_eq!(forwarding::read(&secret, &again).ok(), Some(player));
    }
});
