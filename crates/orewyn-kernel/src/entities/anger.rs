//! The anger of a mob that turns on whoever hurts it, as vanilla does. Whom it goes for and how it
//! looks angry are here; the run and the reach are the mob's.
//!
//! `ponytail:` kept in memory only, so a restart calms every mob. Upgrade path: vanilla's
//! `anger_end_time` and `angry_at` of the entity.

use crate::kernel::entities::{Cube, Role};
use orewyn_shared::world::Vec3;
use orewyn_shared::world::physics::Aabb;
use std::collections::BTreeMap;

use orewyn_shared::world::mobs::{MobPlayer, Monster};
use orewyn_shared::world::ticks::TickRandom;

use crate::kernel::combat::{Cause, Difficulty, Source};
use crate::kernel::melee::Blow;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, MetadataValue};

/// The metadata of `Wolf`: the game time at which its anger ends.
const ANGER_END: u8 = 22;
/// No anger, as vanilla writes it.
const CALM: i64 = -1;
/// The shortest and the longest anger, in ticks: 20 and 39 seconds.
const LASTS: [i32; 2] = [400, 780];
/// How far a hurt mob calls its kind, to the sides and up: its `follow_range`, and 10.
const CALL: [f64; 2] = [16.0, 10.0];
/// How long a monster goes on for a target that it no longer sees.
pub(super) const MEMORY: u32 = 60;
/// The metadata of `Mob`: its flags, and the bit of the raised arms in them.
pub(super) const MOB_FLAGS: u8 = 15;
pub(super) const AGGRESSIVE: i8 = 0x04;
const SALT: u64 = 0x0061_6e67_6572;

/// Whom a mob is angry at.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Anger {
    pub at: EntityId,
    pub(super) left: u32,
    /// A plugin's mind chose them: it lasts until the mind says otherwise, or until they
    /// can no longer be attacked.
    pub(super) chosen: bool,
}

impl State {
    /// `attacker` hurt the mob `victim`: if it is one that turns on them, it and those of
    /// its kind near it that are calm get angry. A tamed one calls only its owner's.
    pub(super) fn provoke(&mut self, victim: EntityId, attacker: EntityId) {
        let Some(e) = self.entities.all.get(&victim) else {
            return;
        };
        // A plugin's mob has a mind of its own, as has one of a world whose mobs are a
        // plugin's.
        if e.owner.is_some() || self.chooses_targets(e.world()) {
            return;
        }
        let (world, position, kind, tame) = (e.world().clone(), e.position, e.kind, e.tame);
        if !self.may_go_for(victim, attacker) {
            return;
        }
        let owner = tame.map(|t| t.owner);
        let monster = self.monster_of(victim);
        let alerts = monster.is_none_or(|m| m.alerts);
        let range = monster.map_or(CALL[0], |m| m.follow_range);
        let near = |at: [f64; 3]| {
            (at[0] - position[0]).abs() <= range
                && (at[1] - position[1]).abs() <= CALL[1]
                && (at[2] - position[2]).abs() <= range
        };
        let area = Aabb {
            min: [
                position[0] - range,
                position[1] - CALL[1],
                position[2] - range,
            ]
            .into(),
            max: [
                position[0] + range,
                position[1] + CALL[1],
                position[2] + range,
            ]
            .into(),
        };
        let around = self.entities.all.close(&world, &area);
        let mut called: Vec<EntityId> = around
            .into_iter()
            .filter_map(|id| Some((id, self.entities.all.get(&id)?)))
            .filter(|&(id, e)| id != victim && e.kind == kind)
            .filter(|(_, e)| e.owner.is_none())
            .filter(|(_, e)| e.anger.is_none() && !e.wounds.is_dying() && near(e.position))
            .filter(|(_, e)| owner.is_none() || e.tame.map(|t| t.owner) == owner)
            .filter(|_| alerts)
            .map(|(id, _)| id)
            .collect();
        called.push(victim);
        for id in called {
            if self.may_go_for(id, attacker) {
                self.anger(id, attacker);
            }
        }
    }

    /// Whether the mob `id` bites and may go for `target`: a player that can be hurt, and
    /// not its owner.
    pub(super) fn may_go_for(&mut self, id: EntityId, target: EntityId) -> bool {
        let Some(e) = self.entities.all.get(&id) else {
            return false;
        };
        let world = e.world().clone();
        let owns = e.tame.is_some_and(|t| {
            let uuid = self.uuid_of(target);
            uuid.is_some_and(|u| u.into_bytes() == t.owner)
        });
        !owns
            && self.bite_of(id).is_some()
            && self.members.get(&target) == Some(&world)
            && !matches!(
                self.mode_of(target),
                GameMode::Creative | GameMode::Spectator
            )
            && !self.deaths.is_dead(target)
            && self.difficulty_of(&world) != Difficulty::Peaceful
    }

    /// Whether the mob `id` is one that turns on whoever hurts it.
    pub(super) fn fights_back(&self, id: EntityId) -> bool {
        self.bite_of(id).is_some()
    }

    fn bite_of(&self, id: EntityId) -> Option<f32> {
        let e = self.entities.all.get(&id)?;
        let mobs = self.chunks.get(e.world())?.providers.mobs.as_ref()?;
        let of_type = mobs.bite(e.kind.info()?.name)?;
        Some(Cube::of(e).map_or(of_type, Cube::damage))
    }

    pub(super) fn monster_of(&self, id: EntityId) -> Option<Monster> {
        let e = self.entities.all.get(&id)?;
        let mobs = self.chunks.get(e.world())?.providers.mobs.as_ref()?;
        mobs.monster(e.kind.info()?.name)
    }

    fn anger(&mut self, id: EntityId, at: EntityId) {
        if self.monster_of(id).is_some() {
            return self.anger_for(id, at, MEMORY);
        }
        let mut random = TickRandom::new(&[self.tick, SALT, id.0]);
        let [least, most] = LASTS;
        let left = random.next_between(least, most).unsigned_abs();
        self.anger_for(id, at, left);
    }

    /// Makes the mob `id` go for `at` for `left` ticks.
    pub(super) fn anger_for(&mut self, id: EntityId, at: EntityId, left: u32) {
        let monster = self.monster_of(id).is_some();
        let Some(world) = self.entities.all.get(&id).map(|e| e.world().clone()) else {
            return;
        };
        let now = self.time_of(&world).game;
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.anger = Some(Anger {
                at,
                left,
                chosen: false,
            });
            // An angry animal does not sit, also one that was only called.
            e.stand_up();
            let shown = if monster {
                (MOB_FLAGS, MetadataValue::Byte(AGGRESSIVE))
            } else {
                let end = now.saturating_add(left.into()).cast_signed();
                (ANGER_END, MetadataValue::Long(end))
            };
            e.describe(vec![shown]);
        }
    }

    /// Counts the anger down, and calms those whose target can no longer be attacked.
    pub(crate) fn tick_anger(&mut self) {
        let angry = self.entities.all.with(Role::Angry);
        let angry: Vec<(EntityId, Anger)> = angry
            .into_iter()
            .filter_map(|id| Some((id, self.entities.all.get(&id)?)))
            .filter(|(_, e)| self.simulates(e))
            .filter_map(|(id, e)| Some((id, e.anger?)))
            .collect();
        for (id, anger) in angry {
            let lasts = if anger.chosen {
                self.may_target(id, anger.at)
            } else {
                anger.left > 1 && self.may_go_for(id, anger.at)
            };
            let monster = self.monster_of(id).is_some();
            let Some(e) = self.entities.all.get_mut(&id) else {
                continue;
            };
            if lasts {
                e.anger = Some(Anger {
                    left: anger.left.saturating_sub(1),
                    ..anger
                });
            } else {
                e.anger = None;
                e.describe(vec![if monster || anger.chosen {
                    (MOB_FLAGS, MetadataValue::Byte(0))
                } else {
                    (ANGER_END, MetadataValue::Long(CALM))
                }]);
            }
        }
    }

    /// The feet of whom each angry mob goes for, when mobs notice them.
    pub(super) fn targets_in_sight(
        &self,
        ids: &[EntityId],
        players: &[MobPlayer],
    ) -> BTreeMap<EntityId, Vec3> {
        ids.iter()
            .filter_map(|&id| {
                let at = self.entities.all.get(&id)?.anger?.at;
                let Some((uuid, _)) = self.players.iter().find(|(_, e)| **e == at) else {
                    return Some((id, self.entities.all.get(&at)?.position.into()));
                };
                let player = players.iter().find(|p| p.id == uuid.as_u128())?;
                Some((id, player.feet))
            })
            .collect()
    }

    /// The bite of the mob `id` on whom it is angry at.
    pub(super) fn mob_bite(&mut self, id: EntityId) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let (Some(anger), position) = (e.anger, e.position) else {
            return;
        };
        // The smallest slime touches without harm.
        let damage = self.bite_of(id).map(|own| self.armed(id, own));
        let Some(damage) = damage.filter(|d| *d > 0.0) else {
            return;
        };
        let data = self.player_settings.combat.as_ref();
        let Some(kind) = data.and_then(|d| d.kind("mob_attack")) else {
            return;
        };
        let source = Source::melee(kind, Cause::Mob, position);
        let mut blow = Blow::new(anger.at, source, damage);
        blow.attacker = Some(id);
        self.strike(blow);
    }
}
