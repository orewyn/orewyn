//! The set of simulated chunks follows the chunks that come and go.

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;

use super::mock::{Memory, Test};
use super::{Pool, origin, providers, run, settings, world};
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
