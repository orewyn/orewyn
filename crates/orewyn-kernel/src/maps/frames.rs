//! Maps in item frames: every player of the world sees them, and they mark where they hang.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_shared::world::{ChunkPos, PlacedBody};

use super::MapShelf;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::map::MapFrame;

/// How often frames are looked at, in ticks, as in vanilla.
const PACE: u64 = 10;

/// The degrees from south that a frame on the side `facing` is turned to.
const fn turned(facing: u8) -> i32 {
    match facing {
        2 => 180,
        3 => 0,
        4 => 90,
        5 => 270,
        _ => -90,
    }
}

impl State {
    /// Keeps the markers of the frames in step with the loaded frames, and returns who sees
    /// which framed map.
    pub(super) fn tick_framed_maps(&mut self, atlas: &MapShelf) -> BTreeSet<(i32, EntityId)> {
        if !self.tick.is_multiple_of(PACE) {
            // Between two looks, the holders that frames made stay.
            return self.charts.holders.keys().copied().collect();
        }
        let framed = self.framed_maps(atlas);
        let mut seen = BTreeSet::new();
        for ((world, id), frames) in &framed {
            for (&player, _) in self.members.iter().filter(|(_, w)| *w == world) {
                self.charts.holders.entry((*id, player)).or_default();
                seen.insert((*id, player));
            }
            Self::hang_map(atlas, world, *id, frames);
        }
        self.unhang_maps(atlas, &framed);
        seen
    }

    /// The loaded frames that hold a map, by world and map.
    fn framed_maps(&self, atlas: &MapShelf) -> BTreeMap<(String, i32), Vec<MapFrame>> {
        let mut found: BTreeMap<(String, i32), Vec<MapFrame>> = BTreeMap::new();
        let items = &self.player_settings.items;
        let Some(format) = items.format.as_ref() else {
            return found;
        };
        let worlds = self.chunks.iter();
        for (world, chunks) in worlds.filter(|(w, _)| self.members.values().any(|m| m == *w)) {
            for chunk in chunks.placed_chunks() {
                for placed in chunk.placed.iter().flatten() {
                    let PlacedBody::Frame(frame) = &placed.body else {
                        continue;
                    };
                    if frame.item.is_empty() {
                        continue;
                    }
                    let stack = format.read_stack(&items.table, &frame.item);
                    let Some(id) = stack.and_then(|s| atlas.store.map_id(&s)) else {
                        continue;
                    };
                    let entity = self.placed_number(world, placed.uuid);
                    let entity = entity.and_then(|e| i32::try_from(e.0).ok()).unwrap_or(0);
                    let frames = found.entry((world.clone(), id)).or_default();
                    frames.push(MapFrame {
                        pos: frame.block,
                        rotation: turned(frame.facing),
                        entity,
                    });
                }
            }
        }
        found
    }

    fn hang_map(atlas: &MapShelf, world: &str, id: i32, frames: &[MapFrame]) {
        let Some(mut map) = atlas.get(id) else { return };
        if !map.tracking || map.dimension != world {
            return;
        }
        let new = frames.iter().filter(|f| !map.frames.contains(f));
        let new: Vec<MapFrame> = new.copied().collect();
        if new.is_empty() {
            return;
        }
        let kept = &mut Arc::make_mut(&mut map).frames;
        kept.retain(|old| new.iter().all(|f| f.pos != old.pos));
        kept.extend(new);
        atlas.put(id, map);
    }

    /// Drops the markers of frames that no longer hold their map.
    fn unhang_maps(&mut self, atlas: &MapShelf, framed: &BTreeMap<(String, i32), Vec<MapFrame>>) {
        let ids: BTreeSet<i32> = self.charts.holders.keys().map(|k| k.0).collect();
        for id in ids {
            let Some(mut map) = atlas.get(id) else {
                continue;
            };
            let Some(chunks) = self.chunks.get(&map.dimension) else {
                continue;
            };
            let hanging = framed.get(&(map.dimension.clone(), id));
            let watched = self.members.values().any(|w| *w == map.dimension);
            // A frame in a chunk that is not loaded stays as the save has it.
            let gone = |f: &MapFrame| {
                let [x, _, z] = f.pos;
                watched
                    && chunks.full(ChunkPos::of_block(x, z)).is_some()
                    && hanging.is_none_or(|h| h.iter().all(|now| now.pos != f.pos))
            };
            if !map.frames.iter().any(gone) {
                continue;
            }
            let kept: Vec<MapFrame> = map.frames.iter().filter(|f| !gone(f)).copied().collect();
            Arc::make_mut(&mut map).frames = kept;
            atlas.put(id, map);
        }
    }
}
