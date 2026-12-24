//! Routing of saved state: for any entries and any new copies, each entry
//! reaches exactly one copy, or is dropped or refused, never two
//! ([ADR 0078](../../../../docs/adr/0078-routing-state-on-a-scope-change.md)).
//! The fuzz target `restore_routing` runs the same function on bytes.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::collections::BTreeSet;

use orewyn::kernel::reload::{Owner, StateEntry, StateKey, route};
use orewyn::plugin::Scope;
use proptest::prelude::*;

fn key() -> impl Strategy<Value = StateKey> {
    let world = prop::sample::select(vec!["a", "b", "c"]).prop_map(str::to_owned);
    prop_oneof![
        Just(StateKey::Instance),
        world.clone().prop_map(StateKey::World),
        (world, -2..2_i32, -2..2_i32).prop_map(|(world, x, z)| StateKey::Section { world, x, z }),
    ]
}

fn entries() -> impl Strategy<Value = Vec<StateEntry>> {
    prop::collection::vec(
        (key(), any::<u8>()).prop_map(|(key, b)| StateEntry {
            key,
            bytes: vec![b],
        }),
        0..30,
    )
}

fn owner() -> impl Strategy<Value = Owner> {
    (
        prop::sample::select(vec![Scope::Instance, Scope::World, Scope::Region]),
        prop::sample::select(vec!["a", "b", "c"]),
        prop::collection::vec((-2..2_i32, -2..2_i32), 0..4),
    )
        .prop_map(|(scope, world, sections)| Owner {
            scope,
            world: world.to_owned(),
            sections: sections.into_iter().collect::<BTreeSet<_>>(),
        })
}

proptest! {
    #[test]
    fn each_entry_ends_in_exactly_one_place(
        entries in entries(),
        owners in prop::collection::vec(owner(), 0..6),
    ) {
        let total = entries.len();
        let routed = route(entries, &owners);
        prop_assert_eq!(routed.per_copy.len(), owners.len());
        let placed: usize = routed.per_copy.iter().map(Vec::len).sum::<usize>()
            + routed.dropped.len()
            + routed.refused.len();
        prop_assert_eq!(placed, total);
        let instance = owners.iter().any(|o| o.scope == Scope::Instance);
        prop_assert!(!instance || (routed.dropped.is_empty() && routed.refused.is_empty()));
        prop_assert!(routed.refused.iter().all(|e| e.key == StateKey::Instance));
    }
}
