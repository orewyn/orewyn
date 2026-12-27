//! The listeners that a vibration may reach.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::vibrations::{Ear, MAX_LISTEN_RANGE};

use super::ears::Key;
use super::line::block_of;
use crate::kernel::entities::living_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::EntityKey;
use crate::model::particles::VibrationTarget;

/// Up to this many listening mobs of a world are each looked up.
const FEW_MOBS: usize = 64;

/// A listener that a vibration may reach.
pub(super) struct Near {
    pub key: Key,
    /// Where it hears.
    pub at: [f64; 3],
    pub to: VibrationTarget,
}

pub(super) fn squared(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum()
}

/// The centre of a block.
pub(crate) fn centre(at: Pos) -> [f64; 3] {
    at.map(|v| f64::from(v) + 0.5)
}

/// Vanilla's test of range, between the blocks of the two.
fn within(source: [f64; 3], listener: [f64; 3], range: u8) -> bool {
    let apart = squared(centre(block_of(source)), centre(block_of(listener)));
    apart <= f64::from(range) * f64::from(range)
}

impl State {
    /// The listeners whose range `source` is in, in blocks by column and then in mobs.
    pub(super) fn listeners_near(&self, world: &str, source: [f64; 3]) -> Vec<Near> {
        let Some(room) = self.vibrations.ears.rooms.get(world) else {
            return Vec::new();
        };
        let mut near = Vec::new();
        let [x, _, z] = block_of(source);
        let reach = i32::from(MAX_LISTEN_RANGE);
        for column_x in (x - reach) >> 4..=(x + reach) >> 4 {
            let columns = (column_x, (z - reach) >> 4)..=(column_x, (z + reach) >> 4);
            for key in room.blocks.range(columns).flat_map(|(_, keys)| keys) {
                let Some((_, listener)) = self.vibrations.ears.all.get(key) else {
                    continue;
                };
                let Ear::Block(block) = listener.ear else {
                    continue;
                };
                let block = <[i32; 3]>::from(block);
                let at = centre(block);
                if within(source, at, listener.range) {
                    near.push(Near {
                        key: key.clone(),
                        at,
                        to: VibrationTarget::Block(block),
                    });
                }
            }
        }
        if !room.mobs.is_empty() {
            self.mobs_near(world, source, &mut near);
        }
        near
    }

    /// The listeners in mobs near `source`. A few listening mobs are looked up one by
    /// one; of many, only those that the grid of tracking has near.
    fn mobs_near(&self, world: &str, source: [f64; 3], near: &mut Vec<Near>) {
        let Some(room) = self.vibrations.ears.rooms.get(world) else {
            return;
        };
        if room.mobs.len() <= FEW_MOBS {
            for (plugin, number) in room.mobs.keys() {
                let key = EntityKey {
                    plugin: plugin.clone(),
                    world: world.to_owned(),
                    number: *number,
                };
                if let Some(&id) = self.entities.owned.get(&key) {
                    self.mob_near(world, id, source, near);
                }
            }
            return;
        }
        let Some(grid) = self.tracking.grids.of(world) else {
            return;
        };
        // More for the eyes above the feet and the move since the last tracking.
        let reach = f64::from(MAX_LISTEN_RANGE) + 8.0;
        let mut ids = Vec::new();
        grid.within_box(
            source.map(|v| v - reach),
            source.map(|v| v + reach),
            &mut ids,
        );
        for id in ids {
            self.mob_near(world, id, source, near);
        }
    }

    /// Adds the listeners in the mob `id` that `source` is in range of.
    fn mob_near(&self, world: &str, id: EntityId, source: [f64; 3], near: &mut Vec<Near>) {
        let Some(entity) = self.entities.all.get(&id) else {
            return;
        };
        let room = self.vibrations.ears.rooms.get(world);
        let keys = entity
            .owner
            .as_ref()
            .and_then(|owner| room?.mobs.get(&(owner.plugin.clone(), owner.number)));
        let Some(keys) = keys else {
            return;
        };
        let size = entity.kind.info().and_then(|k| living_size(k.name));
        let eyes = size.map_or(0.0, |(.., eyes)| f64::from(eyes * entity.scale()));
        let mut at = entity.position;
        at[1] += eyes;
        for key in keys {
            let heard = self.vibrations.ears.all.get(key);
            if heard.is_some_and(|(_, l)| within(source, at, l.range)) {
                #[expect(clippy::cast_possible_truncation, reason = "a height of a few blocks")]
                let y_offset = eyes as f32;
                near.push(Near {
                    key: key.clone(),
                    at,
                    to: VibrationTarget::Entity { id: id.0, y_offset },
                });
            }
        }
    }
}
