//! The light beside a chunk whose last step changes a block that gives light.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx};
use orewyn_shared::world::{Chunk, ChunkLight, ChunkPos, LightSection, SectionLight};

use super::mock::{Dark, Memory};
use super::writes::{Spill, lit_by};
use super::{Arc, Pool, WorldChunks, run};
use crate::model::lighting::Lighting;

const HOME: ChunkPos = ChunkPos { x: 0, z: 0 };
const EAST: ChunkPos = ChunkPos { x: 1, z: 0 };

/// Lights a chunk by the block that the last step of the chunk to the east sets at its corner.
struct Corner;

impl Lighting for Corner {
    fn light(
        &self,
        ctx: &WorldCtx,
        chunk: &Chunk,
        near: &[NeighbourRef<'_>],
    ) -> Result<ChunkLight, String> {
        let corner = near.iter().find(|n| (n.dx, n.dz) == (1, 0));
        let block = corner.and_then(|n| n.chunk.block(n.chunk.pos.x * 16, -63, 0));
        let mut light = Dark.light(ctx, chunk, near)?;
        let level = u8::try_from(block.unwrap_or(0)).map_err(|e| e.to_string())?;
        light.block.fill(SectionLight::Uniform(level));
        Ok(light)
    }

    fn update(&self, _: &[&Chunk], _: &[Pos]) -> Vec<LightSection> {
        Vec::new()
    }
}

#[test]
fn a_chunk_is_lit_again_when_the_one_beside_it_is_finished_later() {
    let pool = Pool::single();
    let lighting: Arc<dyn Lighting> = Arc::new(Corner);
    let mut w = lit_by(
        &Arc::new(Spill::default()),
        &Arc::default(),
        0,
        Some(lighting),
    );
    let light = |w: &WorldChunks| w.full(HOME).unwrap().light_at(false, 0, -64, 0);
    w.request(&[HOME]);
    run(&mut w, &pool, &[], 20);
    assert_eq!(light(&w), Some(0));
    w.request(&[EAST]);
    for _ in 0..20 {
        run(&mut w, &pool, &[], 1);
        w.relight(&pool, true);
    }
    assert!(w.full(EAST).is_some());
    assert_eq!(light(&w), Some(1));
}

/// A world whose chunk `HOME` waits to be lit again, since the one beside it is finished.
fn waiting(mem: &Arc<Memory>) -> WorldChunks {
    let lighting: Arc<dyn Lighting> = Arc::new(Corner);
    let mut w = lit_by(&Arc::new(Spill::default()), mem, 0, Some(lighting));
    for chunk in [HOME, EAST] {
        w.request(&[chunk]);
        run(&mut w, &Pool::single(), &[], 20);
    }
    w
}

fn saved_light(mem: &Memory) -> Option<u8> {
    mem.chunks.lock().unwrap()[&HOME].light_at(false, 0, -64, 0)
}

#[test]
fn a_chunk_that_waits_to_be_lit_again_leaves_with_its_new_light() {
    let (pool, mem) = (Pool::single(), Arc::default());
    let mut w = waiting(&mem);
    w.withdraw(HOME);
    w.withdraw(EAST);
    run(&mut w, &pool, &[], 20);
    for _ in 0..5 {
        w.relight(&pool, true);
        run(&mut w, &pool, &[], 1);
    }
    assert!(w.get(HOME).is_none());
    assert_eq!(saved_light(&mem), Some(1));
}

#[test]
fn a_shutdown_saves_the_new_light_of_a_chunk_that_waits_for_it() {
    let mem = Arc::default();
    waiting(&mem).flush(&Pool::single());
    assert_eq!(saved_light(&mem), Some(1));
}

#[test]
fn only_the_flush_of_a_tick_lights_whole_chunks() {
    let (pool, mem) = (Pool::single(), Arc::default());
    let mut w = waiting(&mem);
    let light = |w: &WorldChunks| w.full(HOME).unwrap().light_at(false, 0, -64, 0);
    w.relight(&pool, false);
    assert_eq!(light(&w), Some(0));
    w.relight(&pool, true);
    assert_eq!(light(&w), Some(1));
}
