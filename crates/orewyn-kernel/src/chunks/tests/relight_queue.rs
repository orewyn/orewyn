//! Which of the chunks that wait to be lit as a whole are lit, and which wait at all.

use std::sync::Mutex;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx};
use orewyn_shared::world::{Chunk, ChunkLight, ChunkPos, LightSection};

use super::mock::{Dark, Test};
use super::writes::{Spill, lit_by};
use super::{Arc, Pool, providers, run, settings, world};
use crate::model::lighting::Lighting;

/// Notes the chunks that it lights. No block change matters to it.
#[derive(Default)]
struct Still {
    lit: Mutex<Vec<ChunkPos>>,
}

impl Lighting for Still {
    fn light(
        &self,
        ctx: &WorldCtx,
        chunk: &Chunk,
        near: &[NeighbourRef<'_>],
    ) -> Result<ChunkLight, String> {
        self.lit.lock().unwrap().push(chunk.pos);
        Dark.light(ctx, chunk, near)
    }

    fn update(&self, _: &[&Chunk], _: &[Pos]) -> Vec<LightSection> {
        Vec::new()
    }

    fn changes_light(&self, _: u32, _: u32) -> bool {
        false
    }
}

#[test]
fn the_chunk_that_has_waited_longest_is_lit_first() {
    let pool = Pool::single();
    let lighting = Arc::new(Still::default());
    let mut p = providers(&Arc::new(Test { calls: 0.into() }), &Arc::default());
    p.lighting = Some(Arc::<Still>::clone(&lighting));
    let mut s = settings();
    s.view_distance = 3;
    let mut w = world(p, s);
    run(&mut w, &pool, &[ChunkPos { x: 0, z: 0 }], 20);
    let last = ChunkPos { x: 3, z: 3 };
    w.light_again(std::iter::once(last));
    let others = (-3..=0).flat_map(|x| (-3..=3).map(move |z| ChunkPos { x, z }));
    w.light_again(others);
    lighting.lit.lock().unwrap().clear();
    w.relight(&pool, true);
    assert!(lighting.lit.lock().unwrap().contains(&last));
}

#[test]
fn a_step_that_writes_nothing_that_gives_or_stops_light_makes_no_chunk_wait() {
    let lighting: Arc<dyn Lighting> = Arc::new(Still::default());
    let generator = Arc::new(Spill::default());
    let mut w = lit_by(&generator, &Arc::default(), 0, Some(lighting));
    for x in 0..2 {
        let chunk = ChunkPos { x, z: 0 };
        w.request(&[chunk]);
        run(&mut w, &Pool::single(), &[], 20);
        assert!(w.full(chunk).is_some());
    }
    assert!(w.relight.is_empty(), "{:?}", w.relight);
}
