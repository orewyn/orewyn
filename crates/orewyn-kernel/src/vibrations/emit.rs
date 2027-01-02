//! What something that happens sends to the listeners near it.

use std::collections::BTreeMap;

use uuid::Uuid;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::vibrations::{Cause, Heard, Vibration};

use super::Flight;
use super::line::{block_of, occluded};
use super::near::squared;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Deed, GameMode};

/// Blocks under which nothing makes a vibration, and through which none passes.
const DAMPENS: &str = "minecraft:dampens_vibrations";
const OCCLUDES: &str = "minecraft:occludes_vibration_signals";

impl State {
    /// Makes what plugins asked for since the last pass.
    pub(crate) fn apply_emitted(&mut self) {
        for (world, made) in self.worlds.take_emitted() {
            let by = made.by.and_then(|u| self.any_by_uuid(Uuid::from_u128(u)));
            self.vibrate(&world, made.vibration, made.position.into(), by, &[]);
        }
    }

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
        if self.vibrations.quiet(world) || self.spectates(by) {
            return;
        }
        if kind.hushed_by_sneaking()
            && let Some(player) = self.sneaker(by)
        {
            self.slipped_past(world, position, player);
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
        // Many listeners share a block, and the line to it is looked at once.
        let mut lines = BTreeMap::new();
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
            if loses {
                continue;
            }
            let stopped = *lines.entry(block_of(near.at)).or_insert_with(|| {
                occluded(position, near.at, |at| self.tagged(world, at, OCCLUDES))
            });
            if stopped {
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
                    position: position.into(),
                    distance,
                    cause,
                },
            };
            self.vibrations.flights.insert(near.key, flight);
        }
    }

    /// Whether wool between the two keeps what happens at `from` from `to`.
    pub(crate) fn muffled(&self, world: &str, from: [f64; 3], to: [f64; 3]) -> bool {
        occluded(from, to, |at| self.tagged(world, at, OCCLUDES))
    }

    /// Whether nothing is heard of what happens to a block of `state`.
    pub(crate) fn dampens(&self, world: &str, state: u32) -> bool {
        let chunks = self.chunks.get(world);
        let name = chunks.and_then(|c| c.registry()?.block_name(state));
        let tagged = self.commands.block_tags.get(DAMPENS);
        name.zip(tagged)
            .is_some_and(|(name, blocks)| blocks.contains(name))
    }

    fn spectates(&self, by: Option<EntityId>) -> bool {
        let player = by.filter(|id| self.roster.has(*id));
        player.is_some_and(|id| self.mode_of(id) == GameMode::Spectator)
    }

    /// The player who causes it, when they sneak.
    fn sneaker(&self, by: Option<EntityId>) -> Option<EntityId> {
        let id = by.filter(|id| self.roster.has(*id))?;
        self.sneaks(id).then_some(id)
    }

    /// `player` made no vibration by sneaking. Their advancements hear of it when a
    /// listener would have taken it: one that counts and has none on its way, as vanilla
    /// asks before it looks for wool.
    fn slipped_past(&mut self, world: &str, position: [f64; 3], player: EntityId) {
        let near = self.listeners_near(world, position);
        let noticed = near.iter().any(|near| {
            let ears = &self.vibrations.ears.all;
            let counts = ears.get(&near.key).is_some_and(|(_, l)| l.avoidable);
            let flight = self.vibrations.flights.get(&near.key);
            counts && flight.is_none_or(|f| f.fresh)
        });
        if noticed {
            self.deed(player, || Deed::AvoidedVibration);
        }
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
}
