//! The set of simulated chunks follows the chunks and the footprints that come and go.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;

use super::mock::{Memory, Test};
use super::{Pool, origin, providers, run, settings, world};
use crate::kernel::region::{Activity, Position};
use crate::kernel::store::EntityId;
use crate::model::Section;

#[test]
fn a_chunk_is_marked_while_it_is_full_and_in_the_footprint() {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let mut w = world(providers(&generator, &mem), settings());
    let pool = Pool::single();
    let here = ChunkPos { x: 0, z: 0 };
    let footprint = BTreeSet::from([Section { x: 0, z: 0 }]);
    assert_eq!(w.simulated(here, 1), None, "no set yet");

    w.mark_simulated(1, Some(&footprint));
    assert_eq!(w.simulated(here, 1), Some(false), "not loaded");
    run(&mut w, &pool, &origin(), 12);
    assert_eq!(w.simulated(here, 1), Some(true), "loaded after the set");
    // A section is 8 by 8 chunks: its whole side counts, the section beside it does not.
    assert_eq!(w.simulated(ChunkPos { x: 1, z: 0 }, 1), Some(true));
    assert_eq!(w.simulated(ChunkPos { x: -1, z: 0 }, 1), Some(false));
    assert_eq!(w.simulated(here, 2), None, "the footprints changed");

    w.mark_simulated(2, Some(&footprint));
    assert_eq!(w.simulated(here, 2), Some(true), "loaded before the set");
    run(&mut w, &pool, &[ChunkPos { x: 100, z: 100 }], 12);
    assert_eq!(w.simulated(here, 2), Some(false), "left memory");
}

#[test]
fn a_set_that_follows_players_is_the_one_made_from_nothing() {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let mut w = world(providers(&generator, &mem), settings());
    // Chunks on both sides of the borders between sections, on both sides of zero.
    let loaded = [-9, -1, 0, 7, 8, 20].map(|x| ChunkPos { x, z: -x });
    run(&mut w, &Pool::single(), &loaded, 20);

    let mut activity = Activity::new(2);
    let mut members = BTreeMap::new();
    let (first, second) = (EntityId(1), EntityId(2));
    // Who is where after each step; `None` has left.
    let steps = [
        (first, Some([0.0, 0.0])),
        (second, Some([300.0, -300.0])),
        (first, Some([140.0, -140.0])),
        (second, Some([-140.0, 140.0])),
        (first, None),
        (first, Some([0.0, 0.0])),
        (second, None),
        (first, None),
    ];
    for (step, (player, at)) in steps.into_iter().enumerate() {
        match at {
            Some([x, z]) => {
                members.insert(player, "world".to_owned());
                activity.place(player, Position::at((x, 0.0, z)));
            }
            None => {
                members.remove(&player);
                activity.forget(player);
            }
        }
        activity.update(&members);
        let footprint = activity.footprint("world");
        w.mark_simulated(activity.revision(), footprint);
        for x in -40..40 {
            for z in -40..40 {
                let pos = ChunkPos { x, z };
                let section = Section::of_block(f64::from(x) * 16.0, f64::from(z) * 16.0);
                let from_nothing =
                    w.full_entry(pos).is_some() && footprint.is_some_and(|f| f.contains(&section));
                assert_eq!(
                    w.simulated(pos, activity.revision()),
                    Some(from_nothing),
                    "step {step}, {pos:?}"
                );
            }
        }
    }
}
