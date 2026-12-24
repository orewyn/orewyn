//! State entries and new copies from bytes: routing never panics, and every
//! entry ends in exactly one of a copy, the dropped list or the refused list.
#![no_main]

use std::collections::BTreeSet;

use libfuzzer_sys::fuzz_target;
use orewyn::kernel::reload::{Owner, StateEntry, StateKey, route};
use orewyn::plugin::Scope;

type RawEntry = (u8, String, i32, i32, Vec<u8>);
type RawOwner = (u8, String, Vec<(i32, i32)>);

fuzz_target!(|input: (Vec<RawEntry>, Vec<RawOwner>)| {
    let (raw_entries, raw_owners) = input;
    let entries: Vec<StateEntry> = raw_entries
        .into_iter()
        .map(|(kind, world, x, z, bytes)| StateEntry {
            key: match kind % 3 {
                0 => StateKey::Instance,
                1 => StateKey::World(world),
                _ => StateKey::Section { world, x, z },
            },
            bytes,
        })
        .collect();
    let owners: Vec<Owner> = raw_owners
        .into_iter()
        .map(|(scope, world, sections)| Owner {
            scope: match scope % 3 {
                0 => Scope::Instance,
                1 => Scope::World,
                _ => Scope::Region,
            },
            world,
            sections: sections.into_iter().collect::<BTreeSet<_>>(),
        })
        .collect();
    let total = entries.len();
    let routed = route(entries, &owners);
    let placed: usize = routed.per_copy.iter().map(Vec::len).sum::<usize>()
        + routed.dropped.len()
        + routed.refused.len();
    assert_eq!(placed, total, "an entry was lost or doubled");
});
