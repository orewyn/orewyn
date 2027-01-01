//! What random ticks keep between ticks: the count of each section and the active chunks.

use std::sync::Arc;

use orewyn_shared::world::{BlockRegistry, ChunkPos};

use super::mock::{Memory, Test};
use super::read_only::REPORT;
use super::{Pool, origin, providers, run, settings, world};
use crate::kernel::chunks::WorldChunks;
use crate::model::tickets::{Ticket, TicketKind};

const HERE: ChunkPos = ChunkPos { x: 0, z: 0 };

/// A loaded world in which random ticks reach stone.
fn stone_ticks() -> WorldChunks {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let mut s = settings();
    s.blocks = BlockRegistry::from_report(REPORT).ok().map(Arc::new);
    let mut w = world(providers(&generator, &mem), s);
    w.ticks.randomly = vec![false, true];
    run(&mut w, &Pool::single(), &origin(), 12);
    w
}

fn counts(w: &mut WorldChunks) -> Vec<u16> {
    w.ticking_sections(HERE)
        .map_or_else(Vec::new, |(_, sections)| sections.to_vec())
}

#[test]
fn the_count_of_a_section_follows_block_changes_and_loading() {
    let mut w = stone_ticks();
    let before = counts(&mut w);
    let at = |x| [x, -40, 1];
    assert!(w.set_block(at(1), 1).is_some());
    assert!(w.set_block(at(2), 1).is_some());
    assert_eq!(counts(&mut w), [before[0], before[1] + 2]);
    assert!(w.set_block(at(1), 0).is_some());
    assert_eq!(counts(&mut w), [before[0], before[1] + 1]);

    let pool = Pool::single();
    run(&mut w, &pool, &[ChunkPos { x: 100, z: 100 }], 12);
    assert!(w.full(HERE).is_none(), "the chunk left");
    run(&mut w, &pool, &origin(), 12);
    assert_eq!(counts(&mut w), [before[0], before[1] + 1]);
}

#[test]
fn a_pick_is_read_only_where_a_block_that_is_reached_may_be() {
    let mut w = stone_ticks();
    counts(&mut w);
    let (air, stone) = ([3, -40, 1], [4, -40, 1]);
    assert_eq!(w.first_reached(HERE, &[stone]), None);
    assert!(w.set_block(stone, 1).is_some());
    assert_eq!(w.first_reached(HERE, &[air, stone]), Some(1));
    assert!(w.set_block(stone, 0).is_some());
    assert_eq!(w.first_reached(HERE, &[air, stone]), None);
}

#[test]
fn the_active_chunks_are_kept_until_a_viewer_the_distance_or_a_ticket_changes() {
    let mut w = stone_ticks();
    let first = w.active(vec![HERE], 1);
    assert_eq!(first.blocks.len(), 9);
    let same = w.active(vec![HERE, HERE], 1);
    assert!(Arc::ptr_eq(&first.blocks, &same.blocks));

    let east = ChunkPos { x: 1, z: 0 };
    let moved = w.active(vec![east], 1);
    assert!(moved.blocks.contains(&ChunkPos { x: 2, z: 0 }));
    assert!(!moved.blocks.contains(&ChunkPos { x: -1, z: 0 }));
    assert_eq!(w.active(vec![east], 2).blocks.len(), 25);

    let chunk = ChunkPos { x: 20, z: 20 };
    w.keep(Ticket {
        kind: TicketKind::Forced,
        chunk,
        ticks_left: 0,
    });
    let kept = w.active(vec![east], 2);
    assert!(kept.blocks.contains(&chunk));
    assert!(w.release(chunk, TicketKind::Forced));
    assert!(!w.active(vec![east], 2).blocks.contains(&chunk));
}
