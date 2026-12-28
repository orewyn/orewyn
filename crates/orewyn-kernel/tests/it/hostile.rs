//! Random decision lists never panic the host: every one is accepted or
//! refused, and what is accepted merges. The fuzz target `decision_lists`
//! runs the same path on bytes.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::collections::BTreeMap;

use orewyn_contracts::{Band, host_events};
use orewyn_kernel::events::resolve::{Decided, Defaults, resolve};
use orewyn_kernel::events::wire::{Datum, Decision, Modifier, Op, Step};
use orewyn_kernel::events::{Origin, ingest};
use orewyn_model::model::Text;
use proptest::prelude::*;

fn datum() -> impl Strategy<Value = Datum> {
    prop_oneof![
        any::<i64>().prop_map(Datum::Int),
        ".{0,40}".prop_map(Datum::Str),
        ".{0,40}".prop_map(|s| Datum::Text(Text::plain(s))),
        prop::collection::vec(any::<u8>(), 0..64).prop_map(Datum::Bytes),
        Just(Datum::Flag),
    ]
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        Just(Op::Allow),
        Just(Op::Cancel),
        datum().prop_map(Op::Override),
        datum().prop_map(Op::Set),
        any::<f64>().prop_map(|f| Op::Modify(Modifier::Plus(f))),
        any::<f64>().prop_map(|f| Op::Modify(Modifier::Times(f))),
        (any::<f64>(), any::<f64>()).prop_map(|(a, b)| Op::Modify(Modifier::Clamp(a, b))),
        datum().prop_map(Op::Add),
        datum().prop_map(Op::Remove),
        ".{0,20}".prop_map(|s| Op::Transform(Step::Color(s))),
        ".{0,20}".prop_map(|s| Op::Transform(Step::Prefix(Text::plain(s)))),
    ]
}

proptest! {
    #[test]
    fn any_decision_list_is_refused_or_merged(
        event in 0usize..4,
        list in prop::collection::vec((0usize..8, op(), 0usize..4, 0u32..3), 0..40),
    ) {
        let events: Vec<_> = host_events().iter().filter(|e| !e.fields.is_empty()).collect();
        let def = events[event % events.len()];
        let declared: BTreeMap<_, _> =
            def.fields.iter().map(|f| (f.name.clone(), f.kinds.clone())).collect();
        let mut decided = Vec::new();
        for (i, (field, op, band, rank)) in list.into_iter().enumerate() {
            let name = def.fields[field % def.fields.len()].name.clone();
            if let Ok(decision) = ingest::check(def, &declared, Decision { field: name, op }, &|_| true) {
                let band = [Band::Admin, Band::Protection, Band::Gameplay, Band::Cosmetic][band];
                let plugin = format!("f:p{}", i % 5).parse().unwrap();
                decided.push(Decided { origin: Origin { band, rank, plugin }, decision });
            }
        }
        let _ = resolve(def, &decided, &BTreeMap::new(), &Defaults::default());
    }
}
