//! Bus payloads from a plugin: no panic, and nothing over the limits is queued.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::plugin::contracts::Handle;
use orewyn::kernel::{Sender, SharedHandles, WorldLimits, Worlds};

const PAYLOAD_LIMIT: usize = 1024;

fuzz_target!(|input: (Vec<u8>, u32, u32, Option<String>, u64)| {
    let (payload, slot, generation, from, region) = input;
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
    let by = Sender {
        plugin: "fuzz:p",
        world: from.as_deref(),
        region,
    };
    let sent = worlds.bus_send(&by, to, &payload);
    if payload.len() > PAYLOAD_LIMIT {
        assert!(sent.is_err(), "a payload over the limit was accepted");
    }
});
