//! Steps that write the chunks around their own, and the step that finishes a chunk.

use std::collections::BTreeSet;
use std::sync::Mutex;

use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator, one_by_one};
use orewyn_shared::world::{BlockPos, Chunk, ChunkPos, Status, StatusPlan, Step};

use super::super::{Providers, WorldChunks};
use super::mock::{Dark, Memory};
use super::{Arc, Pool, origin, run, settings, world};
use crate::model::lighting::Lighting;

const TICKS: usize = 80;

/// Its `features` step marks the chunk and the 8 around it with where it wrote from, and its
/// last step marks the chunk that it finishes.
#[derive(Default)]
pub(super) struct Spill {
    pub writers: Mutex<Vec<ChunkPos>>,
    /// The centres of each tile.
    pub tiles: Mutex<Vec<Vec<ChunkPos>>>,
    /// A chunk whose writing step fails.
    pub bad: Option<ChunkPos>,
}

/// The block that the writer at `from` sets in the chunk at `to`.
fn mark(from: ChunkPos, to: ChunkPos) -> (i32, i32) {
    (to.x * 16 + from.x - to.x + 1, to.z * 16 + from.z - to.z + 1)
}

fn step(status: Status, radius: u8, needs: Status, writes: bool) -> Step {
    Step {
        status,
        radius,
        needs,
        writes,
    }
}

impl WorldGenerator for Spill {
    fn plan(&self, _: &WorldCtx) -> StatusPlan {
        StatusPlan::new(vec![
            step(Status::Carvers, 0, Status::Empty, false),
            step(Status::Features, 1, Status::Carvers, true),
            step(Status::Full, 1, Status::Features, false),
        ])
        .unwrap()
    }

    fn generate(
        &self,
        _: &WorldCtx,
        mut chunk: Chunk,
        status: Status,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        if status == Status::Full {
            if neighbours.len() != 8 || neighbours.iter().any(|n| n.chunk.status < Status::Features)
            {
                return Err("finished before the chunks around it were decorated".to_owned());
            }
            let (x, z) = (chunk.pos.x * 16, chunk.pos.z * 16);
            let _ = chunk.set_block(x, -63, z, 1);
        }
        Ok(chunk)
    }

    fn generate_around(
        &self,
        _: &WorldCtx,
        chunk: Chunk,
        _: Status,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<Vec<Chunk>, String> {
        let from = chunk.pos;
        if self.bad == Some(from) {
            return Err("bad chunk".to_owned());
        }
        self.writers.lock().unwrap().push(from);
        let around = neighbours.iter().map(|n| n.chunk.clone());
        Ok(around
            .chain([chunk])
            .map(|mut to| {
                let (x, z) = mark(from, to.pos);
                let _ = to.set_block(x, -64, z, 1);
                to
            })
            .collect())
    }

    fn generate_tile(
        &self,
        ctx: &WorldCtx,
        region: &[&Chunk],
        centres: &[ChunkPos],
        step: Step,
    ) -> Result<Vec<Chunk>, String> {
        self.tiles.lock().unwrap().push(centres.to_vec());
        one_by_one(self, ctx, region, centres, step)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<BlockPos> {
        None
    }
}

pub(super) fn spilling(
    generator: &Arc<Spill>,
    mem: &Arc<Memory>,
    view: u8,
    lit: bool,
) -> WorldChunks {
    lit_by(
        generator,
        mem,
        view,
        lit.then(|| -> Arc<dyn Lighting> { Arc::new(Dark) }),
    )
}

pub(super) fn lit_by(
    generator: &Arc<Spill>,
    mem: &Arc<Memory>,
    view: u8,
    lighting: Option<Arc<dyn Lighting>>,
) -> WorldChunks {
    let providers = Providers {
        generator: Some(Arc::<Spill>::clone(generator)),
        storage: Some(Arc::<Memory>::clone(mem)),
        lighting,
        ..Providers::default()
    };
    let mut s = settings();
    s.view_distance = view.into();
    world(providers, s)
}

/// A full chunk holds what all 9 writers around it wrote, and was finished.
pub(super) fn whole(w: &WorldChunks, pos: ChunkPos) {
    let chunk = w.full(pos).unwrap();
    for dx in -1..=1 {
        for dz in -1..=1 {
            let from = ChunkPos {
                x: pos.x + dx,
                z: pos.z + dz,
            };
            let (x, z) = mark(from, pos);
            assert_eq!(chunk.block(x, -64, z), Some(1), "{from:?} into {pos:?}");
        }
    }
    assert_eq!(chunk.block(pos.x * 16, -63, pos.z * 16), Some(1));
}

fn square(radius: i32) -> Vec<ChunkPos> {
    (-radius..=radius)
        .flat_map(|x| (-radius..=radius).map(move |z| ChunkPos { x, z }))
        .collect()
}

/// Each two writers that overlap, the one that wrote first in front.
pub(super) fn overlaps(generator: &Spill) -> BTreeSet<(ChunkPos, ChunkPos)> {
    let writers = generator.writers.lock().unwrap();
    let pairs = writers.iter().enumerate().flat_map(|(at, a)| {
        let later = writers.iter().skip(at + 1);
        later.map(move |b| (*a, *b))
    });
    pairs
        .filter(|(a, b)| a.x.abs_diff(b.x) <= 2 && a.z.abs_diff(b.z) <= 2)
        .collect()
}

#[test]
fn a_chunk_asked_alone_is_written_by_the_nine_around_it_in_four_tiles() {
    for lit in [true, false] {
        let generator = Arc::new(Spill::default());
        let mut w = spilling(&generator, &Arc::default(), 0, lit);
        run(&mut w, &Pool::single(), &origin(), TICKS);
        whole(&w, ChunkPos { x: 0, z: 0 });
        let at = |x, z| ChunkPos { x, z };
        let tiles = [
            vec![at(-1, -1), at(-1, 0), at(0, -1), at(0, 0)],
            vec![at(-1, 1), at(0, 1)],
            vec![at(1, -1), at(1, 0)],
            vec![at(1, 1)],
        ];
        assert_eq!(*generator.tiles.lock().unwrap(), tiles, "lit: {lit}");
        assert_eq!(*generator.writers.lock().unwrap(), tiles.concat());
    }
}

#[test]
fn overlapping_writers_run_in_one_order_on_one_worker_and_four() {
    let build = |workers: usize| {
        let generator = Arc::new(Spill::default());
        let mut w = spilling(&generator, &Arc::default(), 2, true);
        let pool = Pool::new(workers).unwrap_or_else(|_| Pool::single());
        run(&mut w, &pool, &origin(), TICKS);
        for pos in square(2) {
            whole(&w, pos);
        }
        let order = overlaps(&generator);
        let chunks = w
            .entries
            .iter()
            .map(|(p, e)| (*p, e.chunk.as_ref().map(|c| (**c).clone())))
            .collect::<Vec<_>>();
        (order, chunks)
    };
    assert_eq!(build(1), build(4));
}

#[test]
fn what_a_step_wrote_into_an_unfinished_chunk_survives_a_restart() {
    let mem = Arc::new(Memory::default());
    let first = Arc::new(Spill::default());
    let mut w = spilling(&first, &mem, 0, true);
    run(&mut w, &Pool::single(), &origin(), TICKS);
    w.flush(&Pool::single());
    drop(w);
    let second = Arc::new(Spill::default());
    let mut w = spilling(&second, &mem, 0, true);
    let beside = ChunkPos { x: 2, z: 0 };
    run(&mut w, &Pool::single(), &[beside], TICKS);
    whole(&w, beside);
    let again = second.writers.lock().unwrap();
    assert!(
        first
            .writers
            .lock()
            .unwrap()
            .iter()
            .all(|p| !again.contains(p)),
        "a decorated chunk is not decorated again"
    );
}

#[test]
fn with_no_storage_a_chunk_that_neighbours_wrote_into_stays() {
    let generator = Arc::new(Spill::default());
    let providers = Providers {
        generator: Some(Arc::<Spill>::clone(&generator)),
        ..Providers::default()
    };
    let mut w = world(providers, settings());
    let pool = Pool::single();
    run(&mut w, &pool, &origin(), TICKS);
    run(&mut w, &pool, &[ChunkPos { x: 3, z: 0 }], TICKS);
    run(&mut w, &pool, &origin(), TICKS);
    for pos in square(1) {
        whole(&w, pos);
    }
}
