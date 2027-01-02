//! The set of ticking chunks after many moves is the one that the viewers and tickets make.

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;
use proptest::prelude::*;

use super::super::mock::{Memory, Test};
use super::super::{providers, settings, world};
use crate::model::tickets::{Ticket, TicketKind};

fn chunk() -> impl Strategy<Value = ChunkPos> {
    (-6..6, -6..6).prop_map(|(x, z)| ChunkPos { x, z })
}

/// The viewers, the simulation distance, and a forced chunk that comes or goes.
fn step() -> impl Strategy<Value = (Vec<ChunkPos>, i32, Option<ChunkPos>)> {
    let viewers = prop::collection::vec(chunk(), 0..5);
    let distance = prop_oneof![9 => Just(2), 1 => 0..4];
    (viewers, distance, prop::option::weighted(0.3, chunk()))
}

fn square(at: ChunkPos, radius: i32) -> impl Iterator<Item = ChunkPos> {
    (-radius..=radius).flat_map(move |x| {
        (-radius..=radius).map(move |z| ChunkPos {
            x: at.x + x,
            z: at.z + z,
        })
    })
}

proptest! {
    #[test]
    fn the_counted_chunks_are_those_of_every_viewer_and_ticket(
        steps in prop::collection::vec(step(), 1..24),
    ) {
        let (generator, mem) = (Arc::new(Test { calls: 0.into() }), Arc::new(Memory::default()));
        let mut w = world(providers(&generator, &mem), settings());
        let mut forced = BTreeSet::new();
        for (viewers, distance, toggle) in steps {
            if let Some(chunk) = toggle {
                if forced.insert(chunk) {
                    w.keep(Ticket { kind: TicketKind::Forced, chunk, ticks_left: 0 });
                } else {
                    forced.remove(&chunk);
                    w.release(chunk, TicketKind::Forced);
                }
            }
            let kind = TicketKind::Forced;
            let (mut blocks, mut random) = (BTreeSet::new(), BTreeSet::new());
            for &at in &viewers {
                blocks.extend(square(at, distance));
                random.extend(square(at, distance));
            }
            for &at in &forced {
                blocks.extend(square(at, kind.block_radius().into()));
                random.extend(square(at, kind.random_radius().into()));
            }
            let active = w.active(viewers, distance);
            prop_assert_eq!(&*active.blocks, &blocks);
            prop_assert_eq!(&*active.random, &random);
        }
    }
}
