use std::sync::Arc;

use orewyn_shared::world::{Chunk, ChunkPos, Dimension, DimensionType, Formats, Strategy};

use crate::kernel::handles::SharedHandles;
use crate::kernel::store::EntityId;
use crate::kernel::worlds::{Reading, WorldLimits, Worlds};
use crate::model::statistics::StatType;
use crate::model::time::WorldTime;

const AT: ChunkPos = ChunkPos { x: 0, z: 0 };

fn worlds() -> Worlds {
    let worlds = Worlds::new(
        SharedHandles::new(),
        "w".to_owned(),
        WorldLimits {
            max_worlds: 4,
            entities: 4,
        },
    );
    worlds.add_world("w", (0.0, 0.0, 0.0), [0.0; 2], true);
    worlds
}

/// A chunk with `state` at the origin.
fn chunk(state: u32) -> Arc<Chunk> {
    chunk_at(AT, state)
}

/// A chunk at `pos` with `state` at its lowest corner.
fn chunk_at(pos: ChunkPos, state: u32) -> Arc<Chunk> {
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 15 },
        biomes: Strategy::Biomes { global_bits: 7 },
    };
    let mut chunk = Chunk::empty(pos, Dimension::OVERWORLD, formats, 0, 0);
    let _ = chunk.set_block(pos.x * 16, 0, pos.z * 16, state);
    Arc::new(chunk)
}

fn block(view: &Worlds) -> Option<u32> {
    view.blocks_at("w", &[[0, 0, 0]])[0]
}

#[test]
fn nothing_is_published_when_nothing_changed() {
    let worlds = worlds();
    worlds.publish_chunks("w", [chunk(1)], &[]);
    worlds.publish_view();
    let first = worlds.latest_view();
    worlds.publish_view();
    assert!(Arc::ptr_eq(&first, &worlds.latest_view()));
    worlds.publish_chunks("w", [chunk(2)], &[]);
    worlds.publish_view();
    assert_eq!(worlds.latest_view().view_number(), first.view_number() + 1);
}

#[test]
fn a_step_that_changes_nothing_publishes_nothing() {
    let worlds = worlds();
    worlds.publish_chunks("w", [chunk(1)], &[]);
    let time = WorldTime {
        day: 5,
        ..WorldTime::default()
    };
    worlds.publish_clock("w", &time, DimensionType::OVERWORLD);
    worlds.publish_view();
    let first = worlds.latest_view();
    // What the kernel does every tick, with nothing to do.
    worlds.publish_chunks("w", [], &[]);
    worlds.drop_fetched();
    worlds.publish_clock("w", &time, DimensionType::OVERWORLD);
    assert!(worlds.take_changed_values().is_empty());
    worlds.publish_carried(std::iter::empty::<(EntityId, u8, std::iter::Empty<_>)>());
    worlds.publish_view();
    assert!(Arc::ptr_eq(&first, &worlds.latest_view()));
}

#[test]
fn a_held_view_stays_and_takes_no_lock_of_the_live_worlds() {
    let worlds = worlds();
    worlds.publish_chunks("w", [chunk(1)], &[]);
    worlds.publish_view();
    let held = worlds.latest_view();
    // A reader in the middle of a read: a shared lock would now block the writes below.
    let reading = held.chunks.read().unwrap();
    for state in 2..102 {
        worlds.publish_chunks("w", [chunk(state)], &[]);
        worlds.publish_view();
    }
    drop(reading);
    assert_eq!(block(&held), Some(1));
    assert_eq!(block(&worlds.latest_view()), Some(101));
}

#[test]
fn a_view_that_nobody_reads_is_freed() {
    let worlds = worlds();
    worlds.publish_view();
    let reading = Reading::default();
    let old = Arc::downgrade(&reading.of(&worlds, "a:b"));
    worlds.publish_chunks("w", [chunk(1)], &[]);
    worlds.publish_view();
    assert!(old.upgrade().is_some(), "the call still reads it");
    reading.end();
    assert!(old.upgrade().is_none());
}

#[test]
fn a_plugin_over_the_limit_is_moved_to_the_newest_view_and_told() {
    let worlds = worlds();
    worlds.publish_chunks("w", [chunk(1)], &[]);
    worlds.publish_view();
    let reading = Reading::default();
    reading.keep(&worlds, "a:b", "lost").unwrap();
    reading.end();
    let held = chunk(1).bytes_apart(Some(&chunk(2)));
    // Shared with the newest view: it holds nothing of its own.
    assert!(worlds.drop_heavy_views(0).is_empty());
    worlds.publish_chunks("w", [chunk(2)], &[]);
    worlds.publish_view();
    assert!(worlds.drop_heavy_views(held).is_empty());
    assert_eq!(block(&reading.of(&worlds, "a:b")), Some(1));
    reading.end();
    let moved = worlds.drop_heavy_views(held - 1);
    assert_eq!(moved, [("a:b".to_owned(), "lost".to_owned())]);
    assert_eq!(block(&reading.of(&worlds, "a:b")), Some(2));
}

#[test]
fn a_view_counts_only_what_the_newest_view_does_not_share() {
    let worlds = worlds();
    let chunks: Vec<_> = (0..400)
        .map(|x| chunk_at(ChunkPos { x, z: 0 }, 1))
        .collect();
    worlds.publish_chunks("w", chunks.iter().cloned(), &[]);
    worlds.publish_view();
    let reading = Reading::default();
    reading.keep(&worlds, "a:b", "lost").unwrap();
    reading.end();
    // One block of each chunk changes, as a clone of the chunk that shares the rest.
    let changed = chunks.into_iter().map(|old| {
        let mut new = Chunk::clone(&old);
        let _ = new.set_block(new.pos.x * 16, 0, 0, 2);
        Arc::new(new)
    });
    worlds.publish_chunks("w", changed, &[]);
    worlds.publish_view();
    assert!(worlds.drop_heavy_views(64 << 20).is_empty());
}

#[test]
fn a_plugin_is_told_of_the_first_view_after_its_writes_were_taken() {
    let worlds = worlds();
    worlds.after_applied("a:b", "done").unwrap();
    assert!(worlds.publish_applied().is_empty(), "nothing was taken");
    let _ = worlds.take();
    let told = worlds.publish_applied();
    assert_eq!(told, [("a:b".to_owned(), "done".to_owned())]);
    assert!(worlds.publish_applied().is_empty());
}

#[test]
fn a_view_keeps_the_progress_of_its_publication_once_a_plugin_reads_it() {
    let worlds = worlds();
    let player = EntityId(1);
    worlds.place(player, "w");
    let handle = worlds.handles().ensure(player);
    let jumps = (StatType::Custom, "minecraft:jump");
    let count = || {
        if let Some(row) = worlds.client_of(player) {
            row.statistics.lock().add(jumps.0, jumps.1, 1);
        }
    };
    count();
    worlds.publish_view();
    assert!(
        worlds.latest_view().progress_of(handle).is_none(),
        "nobody asked"
    );
    worlds.want_progress();
    worlds.publish_view();
    let first = worlds.latest_view();
    worlds.publish_view();
    assert!(
        Arc::ptr_eq(&first, &worlds.latest_view()),
        "nothing changed"
    );
    count();
    let held = |view: &Worlds| view.progress_of(handle).unwrap().statistics;
    assert_eq!(held(&first).get(jumps.0, jumps.1), 1);
    worlds.publish_view();
    assert_eq!(held(&worlds.latest_view()).get(jumps.0, jumps.1), 2);
}

mod published;
mod reads;
