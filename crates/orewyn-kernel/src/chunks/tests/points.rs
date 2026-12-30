//! The index of points of interest: queries, claims and what a save keeps of them.

#![allow(clippy::unwrap_used, reason = "tests")]

use orewyn_shared::world::poi::{Occupancy, poi_type};
use orewyn_shared::world::{BlockPos, BlockRegistry, Chunk};

use super::*;

const AT: [i32; 3] = [3, -60, 5];

fn blocks() -> BlockRegistry {
    let block =
        |name, id| format!(r#""minecraft:{name}":{{"states":[{{"id":{id},"default":true}}]}}"#);
    let report = [block("air", 0), block("composter", 1), block("loom", 2)].join(",");
    BlockRegistry::from_report(&format!("{{{report}}}")).unwrap()
}

/// A world whose storage holds one composter, loaded.
fn composter(mem: &Arc<Memory>) -> WorldChunks {
    let mut w = unloaded_composter(mem);
    run(&mut w, &Pool::single(), &origin(), 3);
    w
}

/// [`composter`] with nothing in memory yet.
fn unloaded_composter(mem: &Arc<Memory>) -> WorldChunks {
    let mut s = settings();
    s.blocks = Some(Arc::new(blocks()));
    let mut chunk = Chunk::empty(ChunkPos { x: 0, z: 0 }, s.dimension, s.formats, 0, 0);
    chunk.status = Status::Full;
    chunk.set_block(AT[0], AT[1], AT[2], 1);
    mem.chunks.lock().unwrap().entry(chunk.pos).or_insert(chunk);
    let providers = Providers {
        spawning: None,
        mobs: None,
        generator: None,
        blocks: Vec::new(),
        storage: Some(Arc::<Memory>::clone(mem)),
        lighting: None,
        physics: None,
    };
    world(providers, s)
}

fn found(w: &WorldChunks, job: &str, occupancy: Occupancy) -> Vec<([i32; 3], i32)> {
    let wanted = [poi_type(job).unwrap()];
    let points = w.points_within([0, 0, 0], 8, &wanted, occupancy);
    points
        .iter()
        .map(|p| (p.pos.into(), p.free_tickets))
        .collect()
}

#[test]
fn a_claim_applies_at_once_and_is_saved() {
    let mem = Arc::new(Memory::default());
    let mut w = composter(&mem);
    assert_eq!(found(&w, "farmer", Occupancy::HasSpace), [(AT, 1)]);
    assert!(!w.release_point(AT), "all are free");
    assert!(w.claim_point(AT));
    assert!(!w.claim_point(AT), "none is free");
    assert!(!w.claim_point([0, -60, 0]), "no point");
    assert_eq!(found(&w, "farmer", Occupancy::HasSpace), []);
    assert_eq!(found(&w, "farmer", Occupancy::IsOccupied), [(AT, 0)]);
    w.flush(&Pool::single());

    let mut again = composter(&mem);
    assert_eq!(found(&again, "farmer", Occupancy::IsOccupied), [(AT, 0)]);
    assert!(again.release_point(AT));
    assert_eq!(found(&again, "farmer", Occupancy::HasSpace), [(AT, 1)]);
}

#[test]
fn the_index_follows_the_blocks() {
    let mem = Arc::new(Memory::default());
    let mut w = composter(&mem);
    assert!(w.claim_point(AT));
    w.set_block(AT, 2);
    assert_eq!(found(&w, "farmer", Occupancy::Any), []);
    assert_eq!(found(&w, "shepherd", Occupancy::Any), [(AT, 1)]);
    w.set_block(AT, 1);
    assert_eq!(found(&w, "farmer", Occupancy::Any), [(AT, 1)]);
    let chunk = w.full(ChunkPos { x: 0, z: 0 }).unwrap();
    let [x, y, z] = AT;
    assert!(!chunk.claims.contains_key(&BlockPos { x, y, z }));
}

#[test]
fn a_ticket_given_back_far_away_loads_the_chunk() {
    let mem = Arc::new(Memory::default());
    let mut w = composter(&mem);
    assert!(w.claim_point(AT));
    w.flush(&Pool::single());

    let mut again = unloaded_composter(&mem);
    again.give_point_back(AT);
    run(&mut again, &Pool::single(), &[], 3);
    again.pay_points_owed();
    assert_eq!(found(&again, "farmer", Occupancy::HasSpace), [(AT, 1)]);
}
