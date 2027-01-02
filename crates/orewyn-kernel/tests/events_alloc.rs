//! What the chain allocates for an event that no plugin decides about: the box of its parts and
//! nothing for its names, its definition or its resolution (#340).
//!
//! One test only: the counting allocator counts every thread.

use std::alloc::System;

use orewyn_contracts::{EventDef, Manifest};
use orewyn_kernel::events::chain::{Applied, Chain, Decide, Driver, New, Raise};
use orewyn_kernel::events::inspector::{Inspector, InspectorSettings};
use orewyn_kernel::events::resolve::{Defaults, Resolution};
use orewyn_kernel::events::state::{Core, Work};
use orewyn_kernel::events::wire::Body;
use orewyn_kernel::events::{Catalog, WorldName};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

const EVENT: &str = "t:p/e";
const EVENTS: usize = 1_000;

/// Plugins that hear the event and say nothing.
struct Silent(Catalog);

impl Driver for Silent {
    fn catalog(&self) -> &Catalog {
        &self.0
    }
    fn defaults(&mut self, _: &Core) -> Defaults {
        Defaults::default()
    }
    fn decide(&mut self, _: usize, _: &EventDef, _: &[&Core]) -> Decide {
        Decide::default()
    }
    fn apply(&mut self, _: &EventDef, _: &Core, _: &Resolution) -> Applied {
        Applied::Ok(Vec::new())
    }
    fn react(&mut self, _: usize, _: &EventDef, _: &[(&Core, &Resolution)]) -> Vec<Raise> {
        Vec::new()
    }
    fn done(&mut self, _: Core, _: &Work) {}
}

#[test]
fn an_event_that_nobody_decides_allocates_only_its_parts() {
    let manifest = Manifest::parse(
        "id = \"t:p\"\nversion = \"1.0.0\"\n\
         [events.defines.\"t:p/e\".field.stop]\ntype = \"flag\"\nmerge = \"veto\"\n\
         kinds = [\"cancel\"]\ntimeout = \"open\"\n",
    )
    .expect("the manifest");
    let mut driver = Silent(Catalog::build(std::iter::once(&manifest)));
    let insp = Inspector::new(&InspectorSettings::default());
    let mut next_id = 0;
    let mut chain = Chain {
        driver: &mut driver,
        insp: &insp,
        next_id: &mut next_id,
        tick: 1,
        max_depth: 8,
    };
    let world = WorldName::from("minecraft:overworld");
    let first: Vec<New> = (0..EVENTS)
        .map(|_| New {
            event: EVENT.into(),
            world: WorldName::clone(&world),
            body: Body::Custom(Vec::new()),
            reply: None,
        })
        .collect();

    let region = Region::new(ALLOC);
    let left = chain.run(first);
    let made = region.change();

    assert!(left.is_empty());
    // One box for each event, and the few lists of the batch as they grow.
    let allocations = made.allocations + made.reallocations;
    assert!(allocations < EVENTS + 100, "{allocations} allocations");
}
