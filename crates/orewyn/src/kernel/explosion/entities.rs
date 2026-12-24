//! What an explosion does to who is near: damage, the push, and what the clients are told.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_shared::world::behaviour::Effect;
use orewyn_shared::world::physics::{Aabb, Physics};

use super::Blast;
use super::exposure::seen;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::combat::{Cause, Source};
use crate::kernel::drops::Content;
use crate::kernel::melee::Blow;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{CombatCommand, GameMode, PlayerCommand};

/// Vanilla's player: its width, height and eyes.
pub(super) const PLAYER: (f64, f64, f64) = (0.6, 1.8, 1.62);
/// The eyes of another entity, as a part of its height.
pub(super) const EYES: f64 = 0.85;
/// The health of a dropped item or an orb.
const ITEM_HEALTH: f64 = 5.0;
/// How near a player must be to be shown an explosion.
const SHOWN: f64 = 64.0;

/// What an explosion does to one box.
pub(super) struct Impact {
    pub(super) damage: f32,
    pub(super) push: [f64; 3],
}

/// Vanilla's damage and knockback for an entity with these feet and eyes.
pub(super) fn impact(
    blast: Blast,
    chunks: &WorldChunks,
    physics: &dyn Physics,
    feet: [f64; 3],
    eyes: f64,
    body: Aabb,
) -> Option<Impact> {
    let far = f64::from(blast.radius) * 2.0;
    let toward: [f64; 3] = std::array::from_fn(|a| feet[a] - blast.center[a]);
    let part = toward.iter().map(|v| v * v).sum::<f64>().sqrt() / far;
    // A position that is no number is out of reach, and would never end the ray test.
    if !part.is_finite() || part > 1.0 {
        return None;
    }
    let mut way = toward;
    way[1] += eyes;
    let length = way.iter().map(|v| v * v).sum::<f64>().sqrt();
    let exposure = f64::from(seen(chunks, physics, blast.center, body));
    let strength = (1.0 - part) * exposure;
    let damage = f64::midpoint(strength * strength, strength) * 7.0 * far + 1.0;
    let push = if length < 1.0e-5 {
        [0.0; 3]
    } else {
        way.map(|v| v / length * strength)
    };
    #[allow(
        clippy::cast_possible_truncation,
        reason = "vanilla's damage is a float"
    )]
    let damage = damage as f32;
    Some(Impact { damage, push })
}

impl State {
    /// Hurts and pushes what the explosion reaches. Returns the players that it pushes.
    pub(super) fn hurt_by(&mut self, world: &str, blast: Blast) -> BTreeMap<EntityId, [f64; 3]> {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return BTreeMap::new();
        };
        let Some(physics) = chunks.providers.physics.as_ref().map(Arc::clone) else {
            return BTreeMap::new();
        };
        self.push_loose(world, blast, &*physics, None);
        self.hurt_carts(world, blast, &*physics);
        self.hurt_players(world, blast, &*physics)
    }

    /// Pushes what a gust reaches `multiplier` times as hard as an explosion, and breaks
    /// nothing.
    pub(super) fn blow_loose(&mut self, world: &str, blast: Blast, multiplier: f64) {
        let chunks = self.chunks.get(world);
        let physics = chunks.and_then(|c| c.providers.physics.as_ref().map(Arc::clone));
        if let Some(physics) = physics {
            self.push_loose(world, blast, &*physics, Some(multiplier));
        }
    }

    /// Items and orbs break or fly, other entities and blocks in the air fly. A `gust` breaks
    /// none and pushes that many times as hard.
    fn push_loose(&mut self, world: &str, blast: Blast, physics: &dyn Physics, gust: Option<f64>) {
        let strength = gust.unwrap_or(1.0);
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        // The blocks in the air come out so that the blocks can be read meanwhile.
        let mut falls = std::mem::take(&mut chunks.falls);
        falls.push(|position, tnt| {
            let body = Aabb::of_entity(position, 0.98, 0.98);
            let eyes = if tnt { 0.0 } else { 0.98 * EYES };
            let hit = impact(blast, chunks, physics, position, eyes, body);
            hit.map(|i| i.push.map(|v| v * strength))
        });
        chunks.falls = falls;
        let mut broken = Vec::new();
        for (&id, e) in &mut self.entities.all {
            if e.world != world {
                continue;
            }
            let (width, height) = match e.loose.as_ref().map(|l| &l.content) {
                Some(Content::Item(_)) => (0.25, 0.25),
                Some(Content::Orb(_)) => (0.5, 0.5),
                // ponytail: every other entity is a player's size. Upgrade path: the sizes of
                // the entity types.
                None => (PLAYER.0, PLAYER.1),
            };
            let body = Aabb::of_entity(e.position, width, height);
            let eyes = height * EYES;
            let Some(hit) = impact(blast, chunks, physics, e.position, eyes, body) else {
                continue;
            };
            // ponytail: netherite and nether stars break too. Upgrade path: the item's
            // damage resistances.
            if gust.is_none() && e.loose.is_some() && f64::from(hit.damage) >= ITEM_HEALTH {
                broken.push(id);
                continue;
            }
            // What nothing moves keeps no velocity.
            if e.loose.is_none() && e.living.is_none() {
                continue;
            }
            e.velocity = std::array::from_fn(|a| e.velocity[a] + hit.push[a] * strength);
            e.pushed = true;
        }
        for id in broken {
            self.remove_entity(id);
        }
    }

    fn hurt_players(
        &mut self,
        world: &str,
        blast: Blast,
        physics: &dyn Physics,
    ) -> BTreeMap<EntityId, [f64; 3]> {
        let mut pushed = BTreeMap::new();
        let here: Vec<EntityId> = self
            .members
            .iter()
            .filter(|(_, w)| *w == world)
            .map(|(&e, _)| e)
            .collect();
        let kind = if blast.respawn_point {
            "bad_respawn_point"
        } else if blast.owner.is_some() {
            "player_explosion"
        } else {
            "explosion"
        };
        let data = self.player_settings.combat.clone();
        let kind = data.and_then(|d| d.kind(kind));
        for player in here {
            let mode = self.worlds.client_of(player).map(|c| c.mode);
            let mode = mode.unwrap_or_default();
            let (Some(at), Some(chunks)) =
                (self.parts.positions.get(&player), self.chunks.get(world))
            else {
                continue;
            };
            if mode == GameMode::Spectator || self.deaths.is_dead(player) {
                continue;
            }
            let feet = at.block();
            let body = Aabb::of_entity(feet, PLAYER.0, PLAYER.1);
            let Some(hit) = impact(blast, chunks, physics, feet, PLAYER.2, body) else {
                continue;
            };
            // Vanilla does not push a flying player.
            let flying = mode == GameMode::Creative
                && self.bodies.get(&player).is_some_and(|b| !b.on_ground);
            if !flying {
                // ponytail: blast protection does not shorten the push. Upgrade path: the
                // explosion knockback resistance attribute, with enchanting in 0.5.0.
                pushed.insert(player, hit.push);
            }
            if let Some(kind) = kind {
                let cause = blast.owner.map_or(Cause::Environment, |_| Cause::Player);
                let source = Source {
                    cause,
                    position: Some(blast.center),
                    ..Source::environment(kind)
                };
                let mut blow = Blow::new(player, source, hit.damage);
                blow.attacker = blast.owner;
                self.strike(blow);
            }
        }
        pushed
    }

    /// The boom and the particles for the players near, and the push of each.
    pub(super) fn show_explosion(
        &mut self,
        world: &str,
        blast: Blast,
        blocks: usize,
        pushed: &BTreeMap<EntityId, [f64; 3]>,
    ) {
        let [x, y, z] = blast.center;
        let near: Vec<EntityId> = self
            .members
            .iter()
            .filter(|(e, w)| {
                *w == world
                    && self.parts.positions.get(e).is_some_and(|p| {
                        let d = [p.x - x, p.y - y, p.z - z];
                        d.iter().map(|v| v * v).sum::<f64>() < SHOWN * SHOWN
                    })
            })
            .map(|(&e, _)| e)
            .collect();
        let sound = self
            .chunks
            .get(world)
            .and_then(|c| c.providers.blocks.iter().find_map(|b| b.explosion_sounds()));
        let Some(Effect::Sound(sound)) = sound.map(|[_, boom]| Effect::Sound(boom)) else {
            return;
        };
        for player in near {
            let command = CombatCommand::Explosion {
                center: blast.center,
                radius: blast.radius,
                blocks: u32::try_from(blocks).unwrap_or(u32::MAX),
                sound: sound.id,
            };
            self.send_command(player, PlayerCommand::Combat(command));
            if let Some(&push) = pushed.get(&player) {
                self.send_command(player, PlayerCommand::Combat(CombatCommand::Impulse(push)));
            }
        }
    }
}
