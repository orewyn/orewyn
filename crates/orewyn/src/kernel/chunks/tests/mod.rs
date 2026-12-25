mod kept;
mod mock;
mod points;
mod read_only;
mod tickets;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use orewyn_shared::world::provider::WorldCtx;
use orewyn_shared::world::{ChunkPos, Dimension, Formats, PaletteKind, Status, Strategy};

use super::{Providers, Settings, WorldChunks};
use crate::kernel::tick::pool::Pool;
use mock::{Dark, Memory, Test};

fn settings() -> Settings {
    Settings {
        dimension_type: "minecraft:overworld".to_owned(),
        dimension: Dimension {
            min_y: -64,
            height: 32,
            sky_light: true,
        },
        formats: Formats {
            blocks: Strategy::Blocks { global_bits: 15 },
            biomes: Strategy::Biomes { global_bits: 6 },
        },
        air: 0,
        blocks: None,
        biome: 0,
        view_distance: 1,
        unload_delay: 5,
        save_interval: 0,
        read_only: false,
        lights_portals: true,
        job_budget: None,
    }
}

fn world(p: Providers, s: Settings) -> WorldChunks {
    let ctx = WorldCtx {
        world: "orewyn:world".to_owned(),
        seed: 7,
        structures: true,
        preset: orewyn_shared::world::Preset::Normal,
    };
    WorldChunks::new(ctx, p, s)
}

fn providers(generator: &Arc<Test>, mem: &Arc<Memory>) -> Providers {
    Providers {
        spawning: None,
        mobs: None,
        generator: Some(Arc::<Test>::clone(generator)),
        blocks: Vec::new(),
        storage: Some(Arc::<Memory>::clone(mem)),
        lighting: Some(Arc::new(Dark)),
        physics: None,
    }
}

fn run(w: &mut WorldChunks, pool: &Pool, at: &[ChunkPos], ticks: usize) {
    for _ in 0..ticks {
        w.tick(pool, at);
    }
}

fn origin() -> [ChunkPos; 1] {
    [ChunkPos { x: 0, z: 0 }]
}

/// The mock generator leaves a biome in the palette that no block has: the chunk that the
/// kernel keeps does not carry it.
#[test]
fn a_generated_chunk_is_kept_packed() {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let mut w = world(providers(&generator, &mem), settings());
    run(&mut w, &Pool::single(), &origin(), 12);
    let chunk = w.full(ChunkPos { x: 0, z: 0 });
    let kinds = chunk.map(|c| (c.sections[0].biomes.kind(), c.sections[0].blocks.kind()));
    assert_eq!(kinds, Some((PaletteKind::Single, PaletteKind::Linear)));
}

#[test]
fn a_viewed_square_reaches_full_and_its_ring_stays_lower() {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let mut w = world(providers(&generator, &mem), settings());
    run(&mut w, &Pool::single(), &origin(), 12);
    for z in -1..=1 {
        for x in -1..=1 {
            let c = w.full(ChunkPos { x, z });
            assert!(c.is_some(), "chunk {x},{z} is full");
        }
    }
    let ring = w.get(ChunkPos { x: 2, z: 2 });
    assert!(ring.is_some_and(|c| c.status < Status::Full));
    assert!(w.full(ChunkPos { x: 2, z: 0 }).is_none());
    // The middle chunk has eight neighbours at features: its light says so.
    let light = w
        .full(ChunkPos { x: 0, z: 0 })
        .and_then(|c| c.light_at(true, 0, -64, 0));
    assert_eq!(light, Some(8));
}

#[test]
fn the_result_is_the_same_on_one_worker_and_four() {
    let build = |workers: usize| {
        let (generator, mem) = (
            Arc::new(Test { calls: 0.into() }),
            Arc::new(Memory::default()),
        );
        let mut w = world(providers(&generator, &mem), settings());
        let pool = Pool::new(workers).unwrap_or_else(|_| Pool::single());
        run(
            &mut w,
            &pool,
            &[ChunkPos { x: 3, z: -2 }, ChunkPos { x: -4, z: 1 }],
            14,
        );
        w.entries
            .iter()
            .map(|(p, e)| (*p, e.chunk.as_ref().map(|c| (**c).clone())))
            .collect::<Vec<_>>()
    };
    assert_eq!(build(1), build(4));
}

#[test]
fn nearest_chunks_get_the_budget_first() {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let mut s = settings();
    s.job_budget = Some(std::time::Duration::ZERO);
    s.view_distance = 3;
    let mut w = world(providers(&generator, &mem), s);
    // One wave of one job each tick on one worker: the first job is the viewer's own chunk.
    w.tick(&Pool::single(), &origin());
    let ahead = w.get(ChunkPos { x: 0, z: 0 }).map(|c| c.status);
    assert_eq!(ahead, Some(Status::Noise));
    assert_eq!(generator.calls.load(Ordering::Relaxed), 2);
}

#[test]
fn an_unwatched_chunk_saves_and_unloads_and_comes_back_from_storage() {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let mut w = world(providers(&generator, &mem), settings());
    let pool = Pool::single();
    run(&mut w, &pool, &origin(), 12);
    let made = generator.calls.load(Ordering::Relaxed);
    let far = [ChunkPos { x: 100, z: 100 }];
    let mut gone = Vec::new();
    for _ in 0..8 {
        gone.extend(w.tick(&pool, &far).unloaded);
    }
    assert!(gone.contains(&ChunkPos { x: 0, z: 0 }));
    assert!(w.get(ChunkPos { x: 0, z: 0 }).is_none());
    assert!(mem.saves.load(Ordering::Relaxed) > 0);
    let before = generator.calls.load(Ordering::Relaxed);
    assert!(before > made, "the far square was generated");
    run(&mut w, &pool, &origin(), 6);
    assert!(w.full(ChunkPos { x: 0, z: 0 }).is_some());
    // Only the chunks that the first visit had not taken to full are generated again.
    let again = generator.calls.load(Ordering::Relaxed) - before;
    assert!(again < made, "{again} calls, first visit {made}");
}

#[test]
fn a_failed_save_keeps_the_chunk_until_it_saves() {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let mut s = settings();
    s.unload_delay = 1;
    let mut w = world(providers(&generator, &mem), s);
    let pool = Pool::single();
    run(&mut w, &pool, &origin(), 12);
    mem.fail_saves.store(100, Ordering::Relaxed);
    let far = [ChunkPos { x: 500, z: 0 }];
    run(&mut w, &pool, &far, 2);
    assert!(
        w.get(ChunkPos { x: 0, z: 0 }).is_some(),
        "the save failed, so it stays"
    );
    assert_eq!(mem.saves.load(Ordering::Relaxed), 0);
    mem.fail_saves.store(0, Ordering::Relaxed);
    run(&mut w, &pool, &far, 3);
    assert!(
        w.get(ChunkPos { x: 0, z: 0 }).is_none(),
        "saved on a later tick, then unloaded"
    );
    assert!(
        mem.chunks
            .lock()
            .is_ok_and(|c| c.contains_key(&ChunkPos { x: 0, z: 0 }))
    );
}

#[test]
fn a_world_with_no_providers_is_void_with_full_sky_light() {
    let mut w = world(Providers::default(), settings());
    run(&mut w, &Pool::single(), &origin(), 2);
    let c = w.full(ChunkPos { x: 1, z: 1 });
    assert!(c.as_ref().is_some_and(|c| c.block(16, -64, 16) == Some(0)));
    assert_eq!(c.and_then(|c| c.light_at(true, 16, -50, 16)), Some(15));
}

#[test]
fn a_world_with_no_providers_and_no_sky_is_dark() {
    let mut s = settings();
    s.dimension.sky_light = false;
    let mut w = world(Providers::default(), s);
    run(&mut w, &Pool::single(), &origin(), 2);
    let c = w.full(ChunkPos { x: 1, z: 1 });
    assert!(c.as_ref().is_some_and(|c| c.light.is_lit()));
    assert_eq!(c.and_then(|c| c.light_at(true, 16, -50, 16)), Some(0));
}

#[test]
fn flush_saves_what_changed() {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let mut w = world(providers(&generator, &mem), settings());
    run(&mut w, &Pool::single(), &origin(), 12);
    w.flush(&Pool::single());
    assert!(mem.chunks.lock().is_ok_and(|c| c.len() >= 9));
    let saves = mem.saves.load(Ordering::Relaxed);
    w.flush(&Pool::single());
    assert_eq!(
        mem.saves.load(Ordering::Relaxed),
        saves,
        "nothing changed, nothing saved"
    );
}
