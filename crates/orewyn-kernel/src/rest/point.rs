//! Where a player with a respawn point comes back.

use orewyn_shared::world::behaviour::{BlockView as _, Pos, Side};

use crate::kernel::chunks::chunk_of;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::tickets::TicketKind;

/// How long a respawn waits for the chunk of its point to load.
const WAIT: u64 = 200;

/// Where to respawn.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Spot {
    pub world: String,
    /// Where to stand and the `[yaw, pitch]` to look; `None` for the world's spawn point.
    pub position: Option<([f64; 3], [f32; 2])>,
    /// The anchor that gave up a charge for this.
    pub depleted: Option<Pos>,
}

impl Spot {
    /// The spawn point of a world.
    pub(crate) fn spawn_of(world: String) -> Self {
        Self {
            world,
            position: None,
            depleted: None,
        }
    }
}

impl State {
    /// Where the dead `player` of `from` comes back, or `None` while the chunk of its bed or
    /// anchor loads. A point that is gone is dropped, and an anchor loses a charge.
    pub(crate) fn respawn_spot(&mut self, player: EntityId, from: &str) -> Option<Spot> {
        let fallback = Spot::spawn_of(self.respawn_world(from));
        let Some(point) = self.rest.points.get(&player).cloned() else {
            return Some(fallback);
        };
        let (world, pos) = (point.dimension.as_str(), point.pos);
        let [x, _, z] = pos.map(f64::from);
        let loaded = self
            .chunks
            .get(world)
            .map(|c| c.full(chunk_of(x, z)).is_some());
        let Some(loaded) = loaded else {
            return Some(fallback);
        };
        if !loaded {
            let deadline = self.tick + WAIT;
            if self.tick < *self.rest.waiting.entry(player).or_insert(deadline) {
                // The ticket of a portal traveller loads and keeps the chunk.
                self.keep_at(world, TicketKind::Portal, pos.map(f64::from));
                return None;
            }
            // Nothing says that the bed is gone, so the point stays.
            self.rest.waiting.remove(&player);
            return Some(fallback);
        }
        self.rest.waiting.remove(&player);
        let bed = self.is_bed(world, pos);
        let anchor = self.name_of_block(world, pos) == Some("minecraft:respawn_anchor")
            && self.charges(world, pos) > 0;
        if !bed && !anchor && !point.forced {
            self.rest.points.remove(&player);
            self.tell_line(player, "block.minecraft.spawn.not_valid", &[], false);
            return Some(fallback);
        }
        if anchor {
            let left = self.charges(world, pos) - 1;
            self.set_property(world, pos, "charges", &left.to_string());
        }
        let facing = if bed {
            self.facing_at(world, pos)
        } else {
            None
        };
        Some(Spot {
            position: Some((self.beside(world, pos, facing), [point.yaw, point.pitch])),
            world: point.dimension,
            depleted: anchor.then_some(pos),
        })
    }

    /// A place to stand by a bed or an anchor: the first free one around it, on its own
    /// level or one below, and else on top of it.
    ///
    /// `ponytail:` vanilla orders the places by the bed's and the sleeper's direction and reads
    /// collision shapes. Upgrade path: vanilla's order of places and the shapes of physics.
    pub(super) fn beside(&self, world: &str, pos: Pos, facing: Option<Side>) -> [f64; 3] {
        let foot = facing.map(|f| f.opposite().from(pos));
        let around = std::iter::once(pos).chain(foot).flat_map(|at| {
            [Side::East, Side::West, Side::South, Side::North].map(|side| side.from(at))
        });
        let around: Vec<Pos> = around.filter(|p| Some(*p) != foot && *p != pos).collect();
        let below = around.iter().map(|&p| Side::Down.from(p));
        let free = around
            .iter()
            .copied()
            .chain(below)
            .find(|&p| self.stands(world, p));
        let [x, y, z] = free.unwrap_or(pos).map(f64::from);
        let lift = if free.is_some() { 0.0 } else { 1.0 };
        [x + 0.5, y + lift, z + 0.5]
    }

    /// Whether a player fits at `pos` with ground under it.
    fn stands(&self, world: &str, pos: Pos) -> bool {
        let Some(chunks) = self.chunks.get(world) else {
            return false;
        };
        let solid = |p: Pos| {
            chunks
                .state(p)
                .and_then(|s| chunks.traits(s))
                .is_some_and(|t| t.blocks_motion || t.fluid)
        };
        !solid(pos) && !solid(Side::Up.from(pos)) && solid(Side::Down.from(pos))
    }
}
