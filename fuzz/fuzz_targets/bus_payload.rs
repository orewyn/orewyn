//! Bus payloads from a plugin: no panic, and nothing over the limits is queued.
#![no_main]

use libfuzzer_sys::fuzz_target;
use loam_contracts::Handle;
use loam_kernel::{SharedHandles, WorldLimits, Worlds};

const PAYLOAD_LIMIT: usize = 1024;

fuzz_target!(|input: (Vec<u8>, u32, u32, Option<String>)| {
    let (payload, slot, generation, from) = input;
    let handles = SharedHandles::new();
    let worlds = Worlds::new(
        handles,
        "a:one".to_owned(),
        WorldLimits {
            max_worlds: 4,
            bus_payload: PAYLOAD_LIMIT,
            bus_per_tick: 8,
        },
    );
    let to = Handle { slot, generation };
    let sent = worlds.bus_send("fuzz:p", from.as_deref(), to, &payload);
    if payload.len() > PAYLOAD_LIMIT {
        assert!(sent.is_err(), "a payload over the limit was accepted");
    }
});
