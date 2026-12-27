//! What something that happens sends to the listeners near it.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::vibrations::{Cause, Ear, Heard, MAX_LISTEN_RANGE, Vibration};

use super::Flight;
use super::ears::Key;
use super::line::{block_of, occluded};
use crate::kernel::entities::living_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;
use crate::model::particles::VibrationTarget;

/// Blocks under which nothing makes a vibration, and through which none passes.
const DAMPENS: &str = "minecraft:dampens_vibrations";
const OCCLUDES: &str = "minecraft:occludes_vibration_signals";

/// A listener that a vibration may reach.
struct Near {
    key: Key,
    /// Where it hears.
    at: [f64; 3],
    to: VibrationTarget,
}

fn squared(a: [f64; 3], b: [f64; 3]) -> f64 {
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
    /// Something of `kind` happened at `position`, caused by `by`. `through` are the
    /// blocks that it happened to or on.
    pub(crate) fn vibrate(
        &mut self,
        world: &str,
        kind: Vibration,
        position: [f64; 3],
        by: Option<EntityId>,
        through: &[Pos],
    ) {
        if self.vibrations.quiet(world) || self.hushed(kind, by) {
            return;
        }
        if through.iter().any(|&at| self.tagged(world, at, DAMPENS)) {
            return;
        }
        let near = self.listeners_near(world, position);
        if near.is_empty() {
            return;
        }
        let tick = self.tick;
        let mut cause = None;
        for near in near {
            let distance = squared(position, near.at).sqrt();
            let held = self.vibrations.flights.get(&near.key);
            // Of those of one tick the nearest wins, then the highest frequency.
            let loses = held.is_some_and(|f| {
                let better = distance < f.heard.distance
                    || distance <= f.heard.distance
                        && kind.frequency() > f.heard.vibration.frequency();
                !f.fresh || !better
            });
            if loses || occluded(position, near.at, |at| self.tagged(world, at, OCCLUDES)) {
                continue;
            }
            let cause = cause.get_or_insert_with(|| self.cause_of(by));
            let mut cause = cause.clone();
            if let Some(cause) = &mut cause {
                cause.number = by.and_then(|id| self.number_of(id, &near.key.0));
            }
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a distance in range is small and not negative"
            )]
            let travels = distance.floor() as u64;
            let flight = Flight {
                world: world.to_owned(),
                fresh: true,
                due: tick + travels,
                travels,
                to: near.to,
                heard: Heard {
                    listener: near.key.1,
                    vibration: kind,
                    position,
                    distance,
                    cause,
                },
            };
            self.vibrations.flights.insert(near.key, flight);
        }
    }

    /// Whether nothing is heard of what happens to a block of `state`.
    pub(crate) fn dampens(&self, world: &str, state: u32) -> bool {
        let chunks = self.chunks.get(world);
        let name = chunks.and_then(|c| c.registry()?.block_name(state));
        let tagged = self.commands.block_tags.get(DAMPENS);
        name.zip(tagged)
            .is_some_and(|(name, blocks)| blocks.contains(name))
    }

    /// Whether whoever causes it makes no vibration.
    fn hushed(&self, kind: Vibration, by: Option<EntityId>) -> bool {
        let Some(id) = by.filter(|id| self.members.contains_key(id)) else {
            return false;
        };
        let sneaks = self.bodies.get(&id).is_some_and(|b| b.stance.sneaking);
        self.mode_of(id) == GameMode::Spectator || sneaks && kind.hushed_by_sneaking()
    }

    /// Whether the block at `at` has the block tag.
    fn tagged(&self, world: &str, at: Pos, tag: &str) -> bool {
        let name = self.chunks.get(world).and_then(|c| c.block_name_at(at));
        let tagged = self.commands.block_tags.get(tag);
        name.zip(tagged)
            .is_some_and(|(name, blocks)| blocks.contains(name))
    }

    fn number_of(&self, id: EntityId, plugin: &str) -> Option<u32> {
        let owner = self.entities.all.get(&id)?.owner.as_ref()?;
        (owner.plugin == plugin).then_some(owner.number)
    }

    fn cause_of(&self, by: Option<EntityId>) -> Option<Cause> {
        let id = by?;
        if let Some(entity) = self.entities.all.get(&id) {
            return Some(Cause {
                uuid: entity.uuid.as_u128(),
                kind: entity.kind.info()?.name.to_owned(),
                number: None,
            });
        }
        Some(Cause {
            uuid: self.uuid_of(id)?.as_u128(),
            kind: "player".to_owned(),
            number: None,
        })
    }

    /// The listeners whose range `source` is in, in blocks by column and then in mobs.
    fn listeners_near(&self, world: &str, source: [f64; 3]) -> Vec<Near> {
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

    /// The listeners in the mobs near `source`, found in the grid that tracking keeps.
    fn mobs_near(&self, world: &str, source: [f64; 3], near: &mut Vec<Near>) {
        let Some(grid) = self.tracking.grids.of(world) else {
            return;
        };
        // A block more for the eyes above the feet and the move since the last tracking.
        let reach = f64::from(MAX_LISTEN_RANGE) + 8.0;
        let mut ids = Vec::new();
        grid.within_box(
            source.map(|v| v - reach),
            source.map(|v| v + reach),
            &mut ids,
        );
        let Some(room) = self.vibrations.ears.rooms.get(world) else {
            return;
        };
        for id in ids {
            let Some(entity) = self.entities.all.get(&id) else {
                continue;
            };
            let Some(owner) = &entity.owner else {
                continue;
            };
            let Some(keys) = room.mobs.get(&(owner.plugin.clone(), owner.number)) else {
                continue;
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
}
