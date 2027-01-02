//! Chunks that tickets keep: how far each kind reaches and when a portal's goes.

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;

use super::mock::{Memory, Test};
use super::writes::{Spill, spilling, whole};
use super::{Pool, providers, run, settings, world};
use crate::model::tickets::{Ticket, TicketKind};

mod counted;

fn ticket(kind: TicketKind) -> Ticket {
    Ticket {
        kind,
        chunk: ChunkPos { x: 20, z: 20 },
        ticks_left: kind.timeout().unwrap_or(0),
    }
}

#[test]
fn the_chunks_of_one_forceload_are_one_request_and_decorate_side_by_side() {
    let generator = Arc::new(Spill::default());
    let mut w = spilling(&generator, &Arc::default(), 0, true);
    let area = |x: i32| (0..8).map(move |z| ChunkPos { x, z });
    let chunks: Vec<ChunkPos> = (0..8).flat_map(area).collect();
    assert_eq!(w.force(chunks.clone()), chunks);
    assert_eq!(w.kept.requests, 1);
    // Terrain, the four turns, and the last step with its light.
    run(&mut w, &Pool::single(), &[], 8);
    for pos in chunks {
        whole(&w, pos);
    }
}

#[test]
fn a_ticket_loads_and_ticks_as_far_as_vanillas_level_says() {
    for (kind, loaded, block, random) in
        [(TicketKind::Forced, 2, 1, 0), (TicketKind::Portal, 3, 2, 1)]
    {
        let (generator, mem) = (
            Arc::new(Test { calls: 0.into() }),
            Arc::new(Memory::default()),
        );
        let mut w = world(providers(&generator, &mem), settings());
        let pool = Pool::single();
        w.keep(ticket(kind));
        run(&mut w, &pool, &[], 40);
        let full = |dx: i32| w.full(ChunkPos { x: 20 + dx, z: 20 }).is_some();
        assert!(full(loaded) && !full(loaded + 1), "{kind:?}");
        let (mut blocks, mut randoms) = (BTreeSet::new(), BTreeSet::new());
        w.kept.ticking(&mut blocks, &mut randoms);
        let side = |r: usize| (2 * r + 1) * (2 * r + 1);
        assert_eq!((blocks.len(), randoms.len()), (side(block), side(random)));
    }
}

#[test]
fn a_portal_ticket_goes_after_300_ticks_and_its_chunks_leave() {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let mut w = world(providers(&generator, &mem), settings());
    let pool = Pool::single();
    w.keep(ticket(TicketKind::Portal));
    w.keep(ticket(TicketKind::Forced));
    for _ in 0..299 {
        w.expire_tickets();
    }
    assert_eq!(w.kept.tickets().len(), 2);
    w.expire_tickets();
    assert_eq!(w.kept.tickets(), [ticket(TicketKind::Forced)]);
    assert!(w.release(ChunkPos { x: 20, z: 20 }, TicketKind::Forced));
    run(&mut w, &pool, &[], 40);
    assert!(w.is_empty(), "{} chunks are left", w.len());
}

#[test]
fn a_reset_world_keeps_its_tickets_and_counts_them_once() {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let mut w = world(providers(&generator, &mem), settings());
    let pool = Pool::single();
    let at = ChunkPos { x: 20, z: 20 };
    w.keep(ticket(TicketKind::Forced));
    run(&mut w, &pool, &[at], 40);
    w.reset();
    run(&mut w, &pool, &[at], 40);
    assert!(w.full(ChunkPos { x: 22, z: 20 }).is_some());
    w.release(at, TicketKind::Forced);
    run(&mut w, &pool, &[at], 40);
    // What is left is what a world with the viewer alone holds.
    let mut alone = world(providers(&generator, &mem), settings());
    run(&mut alone, &pool, &[at], 40);
    assert_eq!(w.len(), alone.len());
}
