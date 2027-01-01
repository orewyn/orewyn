//! Armour stands in the way of moving blocks. They are chunk data, not entities of the store.

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::{SavedPlaced, Vec3};

use super::met::Met;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::entities::Gravity;
use crate::kernel::placed::has_body;
use crate::kernel::structure_blocks::placed_size;
use crate::kernel::tick::State;

/// A stand that moving blocks met in this tick.
struct Shoved {
    placed: SavedPlaced,
    position: [f64; 3],
    velocity: [f64; 3],
    on_ground: bool,
    pushed: bool,
    moved: [f64; 3],
}

/// The stands near the moving blocks of one world, by UUID.
#[derive(Default)]
pub(super) struct Stands(BTreeMap<[u8; 16], Shoved>);

impl Stands {
    /// Lets `push` meet the stands near the block at `pos`.
    pub(super) fn meet(&mut self, chunks: &WorldChunks, pos: Pos, push: impl Fn(&mut Met<'_>)) {
        for placed in chunks.placed_near(pos) {
            if !has_body(&placed) {
                continue;
            }
            let stand = self.0.entry(placed.uuid).or_insert_with(|| {
                let known = chunks.stands.get(&placed.uuid);
                Shoved {
                    position: placed.position.into(),
                    velocity: known.map_or([0.0; 3], |s| s.velocity),
                    on_ground: known.is_some_and(|s| s.on_ground),
                    pushed: false,
                    moved: [0.0; 3],
                    placed,
                }
            });
            let [width, height] = placed_size(&stand.placed, [1, 1]);
            let mut met = Met {
                position: &mut stand.position,
                velocity: &mut stand.velocity,
                on_ground: stand.on_ground,
                ghost: matches!(Gravity::stored(&stand.placed.nbt), Gravity::Off),
                width,
                height,
                pushed: stand.pushed,
                moved: stand.moved,
            };
            push(&mut met);
            (stand.pushed, stand.moved) = (met.pushed, met.moved);
        }
    }
}

impl State {
    /// Keeps where the moving blocks left the stands, and the speed that slime gave them.
    pub(super) fn keep_stands(&mut self, world: &str, stands: Stands) {
        for (uuid, stand) in stands.0 {
            if self.stand_rides(world, uuid) {
                continue;
            }
            let Some(chunks) = self.chunks.get_mut(world) else {
                return;
            };
            chunks.stands.entry(uuid).or_default().velocity = stand.velocity;
            if stand.pushed {
                let from = stand.placed.position;
                let mut placed = stand.placed;
                placed.position = Vec3::from(stand.position);
                self.keep_or_lose(world, from, placed);
            }
        }
    }
}
