//! The recorded states of events form a path in the allowed graph, and
//! each child completes before its parent continues.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::collections::BTreeMap;

use orewyn::kernel::events::chain::{Applied, Chain, Decide, Driver, New, Raise};
use orewyn::kernel::events::inspector::{Inspector, InspectorSettings};
use orewyn::kernel::events::resolve::{Decided, Defaults, Resolution};
use orewyn::kernel::events::state::{Core, Work};
use orewyn::kernel::events::wire::{Body, Decision, Op};
use orewyn::kernel::events::{Catalog, Origin};
use orewyn::plugin::{Band, EventDef, Manifest};
use proptest::prelude::*;

const EVENT: &str = "t:p/e";

/// A driver whose behaviour comes from the payload of each event: its first
/// byte picks the number of children, whether the event is cancelled and
/// whether a react handler raises another event.
struct Fake {
    catalog: Catalog,
}

fn children(p: &[u8]) -> Vec<Raise> {
    let n = usize::from(p.first().copied().unwrap_or(0) % 3);
    (0..n)
        .filter_map(|i| p.get(1 + i..))
        .filter(|rest| !rest.is_empty())
        .map(|rest| Raise {
            event: EVENT.to_owned(),
            world: String::new(),
            region: None,
            payload: rest.to_vec(),
        })
        .collect()
}

fn payload(c: &Core) -> &[u8] {
    match &c.body {
        Body::Custom(p) => p,
        _ => &[],
    }
}

impl Driver for Fake {
    fn catalog(&self) -> &Catalog {
        &self.catalog
    }
    fn defaults(&mut self, _: &Core) -> Defaults {
        Defaults::default()
    }
    fn decide(&mut self, _: &EventDef, items: &[&Core]) -> Decide {
        let origin = Origin {
            band: Band::Gameplay,
            rank: 0,
            plugin: "t:p".parse().unwrap(),
        };
        Decide {
            per_item: items
                .iter()
                .map(|c| {
                    if payload(c).first().is_some_and(|b| b % 4 == 0) {
                        vec![Decided {
                            origin: origin.clone(),
                            decision: Decision {
                                field: "stop".to_owned(),
                                op: Op::Cancel,
                            },
                        }]
                    } else {
                        Vec::new()
                    }
                })
                .collect(),
            faults: Vec::new(),
        }
    }
    fn apply(&mut self, _: &EventDef, core: &Core, _: &Resolution) -> Applied {
        Applied::Ok(children(payload(core)))
    }
    fn react(&mut self, _: &EventDef, items: &[(&Core, &Resolution)]) -> Vec<Raise> {
        items
            .iter()
            .filter(|(c, _)| payload(c).first().is_some_and(|b| b % 5 == 0))
            .filter_map(|(c, _)| payload(c).get(1..).filter(|r| !r.is_empty()))
            .map(|rest| Raise {
                event: EVENT.to_owned(),
                world: String::new(),
                region: None,
                payload: rest.to_vec(),
            })
            .collect()
    }
    fn done(&mut self, _: Core, _: &Work) {}
}

fn catalog() -> Catalog {
    let m = Manifest::parse(
        "id = \"t:p\"\nversion = \"1.0.0\"\nkind = \"extension\"\n\
         [events.defines.\"t:p/e\".field.stop]\ntype = \"flag\"\nmerge = \"veto\"\n\
         kinds = [\"cancel\"]\ntimeout = \"open\"\n",
    )
    .unwrap();
    Catalog::build(std::iter::once(&m))
}

const NEXT: &[(&str, &[&str])] = &[
    ("raised", &["deciding", "done"]),
    ("deciding", &["resolved"]),
    ("resolved", &["applying", "done"]),
    ("applying", &["reacting", "done"]),
    ("reacting", &["done"]),
    ("done", &[]),
];

fn run(starts: &[Vec<u8>], depth: u32) -> Vec<serde_json::Value> {
    let insp = Inspector::new(&InspectorSettings::default());
    let mut next_id = 0;
    let mut chain = Chain {
        driver: &mut Fake { catalog: catalog() },
        insp: &insp,
        next_id: &mut next_id,
        tick: 1,
        max_depth: depth,
    };
    let first = starts
        .iter()
        .map(|p| New {
            event: EVENT.to_owned(),
            world: String::new(),
            region: None,
            body: Body::Custom(p.clone()),
            reply: None,
        })
        .collect();
    let _ = chain.run(first);
    insp.records()
        .into_iter()
        .filter(|r| r.get("state").is_some())
        .collect()
}

proptest! {
    #[test]
    fn states_form_a_path_and_children_finish_before_the_parent_continues(
        starts in prop::collection::vec(prop::collection::vec(any::<u8>(), 1..8), 1..5),
        depth in 1u32..6,
    ) {
        let records = run(&starts, depth);
        let mut by_event: BTreeMap<u64, Vec<(usize, String)>> = BTreeMap::new();
        for (at, r) in records.iter().enumerate() {
            by_event.entry(r["event"].as_u64().unwrap()).or_default().push((at, r["state"].as_str().unwrap().to_owned()));
        }
        for (id, path) in &by_event {
            prop_assert_eq!(path[0].1.as_str(), "raised", "event {} starts raised", id);
            for w in path.windows(2) {
                let allowed = NEXT.iter().find(|(s, _)| *s == w[0].1).unwrap().1;
                prop_assert!(allowed.contains(&w[1].1.as_str()), "{} -> {} is not an edge", w[0].1, w[1].1);
            }
        }
        for r in &records {
            let (Some(parent), Some(child)) = (r["parent"].as_u64(), r["event"].as_u64()) else { continue };
            let done = by_event[&child].iter().find(|(_, s)| s == "done").map(|(at, _)| *at);
            let after = by_event[&parent].iter().find(|(_, s)| s == "reacting").map(|(at, _)| *at);
            if let (Some(done), Some(after)) = (done, after) {
                prop_assert!(done < after, "child {} finished after parent {} reacted", child, parent);
            }
        }
    }
}
