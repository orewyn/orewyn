//! What the loaded chunks of a world show from above.

use std::sync::Arc;

use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::{ChunkPos, HeightmapKind};

use super::MapShelf;
use super::draw::{self, Column, Land};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::map::MapData;

/// The land of one world, with what each block state looks like on a map.
struct Loaded<'a> {
    chunks: &'a WorldChunks,
    blocks: &'a [u32],
}

impl Loaded<'_> {
    fn entry(&self, state: u32) -> u32 {
        let at = usize::try_from(state).ok();
        at.and_then(|at| self.blocks.get(at).copied()).unwrap_or(0)
    }
}

/// The map colour of bedrock.
const BEDROCK: u8 = 11;

/// The map colour of an entry of [`Loaded::blocks`].
fn color(entry: u32) -> u8 {
    entry.to_le_bytes()[0]
}

/// The colour of an entry at the top of a fluid column.
fn surface(entry: u32) -> u8 {
    entry.to_le_bytes()[1]
}

fn fluid(entry: u32) -> bool {
    entry.to_le_bytes()[2] != 0
}

impl Land for Loaded<'_> {
    fn column(&self, x: i32, z: i32) -> Option<Column> {
        let chunk = self.chunks.full(ChunkPos::of_block(x, z))?;
        let min_y = chunk.dimension.min_y;
        let [cx, cz] = [x, z].map(|v| usize::try_from(v.rem_euclid(16)).unwrap_or(0));
        let above = chunk.heightmaps.get(HeightmapKind::WorldSurface, cx, cz)?;
        let block = |y: i32| chunk.block(x, y, z).map_or(0, |s| self.entry(s));
        let mut y = min_y + i32::from(above);
        if y <= min_y {
            // An empty column shows as bedrock.
            return Some(Column {
                color: BEDROCK,
                height: y,
                depth: 0,
            });
        }
        let mut top;
        loop {
            y -= 1;
            top = block(y);
            if color(top) != 0 || y <= min_y {
                break;
            }
        }
        let mut depth = 0;
        let mut shade = color(top);
        if y > min_y && fluid(top) {
            let mut below = y - 1;
            loop {
                let next = block(below);
                below -= 1;
                depth += 1;
                if below <= min_y || !fluid(next) {
                    break;
                }
            }
            shade = surface(top);
        }
        Some(Column {
            color: shade,
            height: y,
            depth,
        })
    }

    fn ceiling(&self) -> bool {
        // ponytail: only the Nether has a ceiling among the vanilla dimension types. Upgrade
        // path: keep `has_ceiling` with the settings of a world.
        self.chunks.dimension_type() == "minecraft:the_nether"
    }
}

impl State {
    /// One pass of drawing around a player who holds the map `id`. Returns what changed.
    pub(super) fn draw_map(
        &mut self,
        player: EntityId,
        mut map: Arc<MapData>,
        id: i32,
        step: u32,
        shelf: &MapShelf,
    ) -> Option<[u8; 4]> {
        let chunks = self.chunks.get(&map.dimension)?;
        let at = self.activity.positions.get(&player)?;
        #[allow(clippy::cast_possible_truncation, reason = "a block coordinate; saturates")]
        let at = [at.x, at.z].map(|v| v.floor() as i32);
        let land = Loaded {
            chunks,
            blocks: &self.player_settings.map_rules.blocks,
        };
        // Only a pass that changes the drawing copies it and marks it for the next save.
        let changed = draw::draw(Arc::make_mut(&mut map), &land, at, step)?;
        shelf.put(id, map);
        Some(changed)
    }
}
