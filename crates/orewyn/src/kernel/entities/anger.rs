//! The anger of a mob that turns on whoever hurts it, as `NeutralMob`, `HurtByTargetGoal`
//! and `Mob.doHurtTarget` of 26.4.1. Whom it goes for and how it looks angry are here; the
//! run and the reach are the mob's.
//!
//! `ponytail:` kept in memory only, so a restart calms every mob. Upgrade path: vanilla's
//! `anger_end_time` and `angry_at` of the entity.

use std::collections::BTreeMap;

use orewyn_shared::world::mobs::MobPlayer;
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
const SALT: u64 = 0x0061_6e67_6572;

/// Whom a mob is angry at.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Anger {
    pub at: EntityId,
    left: u32,
}

impl State {
    /// `attacker` hurt the mob `victim`: if it is one that turns on them, it and those of
    /// its kind near it that are calm get angry. A tamed one calls only its owner's.
    pub(super) fn provoke(&mut self, victim: EntityId, attacker: EntityId) {
        let Some(e) = self.entities.all.get(&victim) else {
            return;
        };
        let (world, position, kind, tame) = (e.world.clone(), e.position, e.kind, e.tame);
        if !self.may_go_for(victim, attacker) {
            return;
        }
        let owner = tame.map(|t| t.owner);
        let near = |at: [f64; 3]| {
            (at[0] - position[0]).abs() <= CALL[0]
                && (at[1] - position[1]).abs() <= CALL[1]
                && (at[2] - position[2]).abs() <= CALL[0]
        };
        let mut called: Vec<EntityId> = self
            .entities
            .all
            .iter()
            .filter(|&(&id, e)| id != victim && e.world == world && e.kind == kind)
            .filter(|(_, e)| e.anger.is_none() && !e.wounds.is_dying() && near(e.position))
            .filter(|(_, e)| owner.is_none() || e.tame.map(|t| t.owner) == owner)
            .map(|(&id, _)| id)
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
    fn may_go_for(&mut self, id: EntityId, target: EntityId) -> bool {
        let Some(e) = self.entities.all.get(&id) else {
            return false;
        };
        let world = e.world.clone();
        let owns = e.tame.is_some_and(|t| {
            let uuid = self.player_uuid(target);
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
        let mobs = self.chunks.get(&e.world)?.providers.mobs.as_ref()?;
        mobs.bite(e.kind.info()?.name)
    }

    fn anger(&mut self, id: EntityId, at: EntityId) {
        let Some(world) = self.entities.all.get(&id).map(|e| e.world.clone()) else {
            return;
        };
        let now = self.time_of(&world).game;
        let mut random = TickRandom::new(&[self.tick, SALT, id.0]);
        let [least, most] = LASTS;
        let left = random.next_between(least, most).unsigned_abs();
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.anger = Some(Anger { at, left });
            // A hurt animal stands up.
            if let Some(tame) = e.tame.filter(|t| t.sitting) {
                e.tamed(orewyn_shared::world::mobs::Tame {
                    sitting: false,
                    ..tame
                });
            }
            let end = now.saturating_add(left.into()).cast_signed();
            e.describe(vec![(ANGER_END, MetadataValue::Long(end))]);
        }
    }

    /// Counts the anger down, and calms those whose target can no longer be attacked.
    pub(crate) fn tick_anger(&mut self) {
        let angry: Vec<(EntityId, Anger)> = self
            .entities
            .all
            .iter()
            .filter(|(_, e)| self.simulates(e))
            .filter_map(|(&id, e)| Some((id, e.anger?)))
            .collect();
        for (id, anger) in angry {
            let lasts = anger.left > 1 && self.may_go_for(id, anger.at);
            let Some(e) = self.entities.all.get_mut(&id) else {
                continue;
            };
            if lasts {
                e.anger = Some(Anger {
                    left: anger.left - 1,
                    ..anger
                });
            } else {
                e.anger = None;
                e.describe(vec![(ANGER_END, MetadataValue::Long(CALM))]);
            }
        }
    }

    /// The feet of whom each angry mob goes for, when mobs notice them.
    pub(super) fn targets_in_sight(
        &self,
        ids: &[EntityId],
        players: &[MobPlayer],
    ) -> BTreeMap<EntityId, [f64; 3]> {
        ids.iter()
            .filter_map(|&id| {
                let at = self.entities.all.get(&id)?.anger?.at;
                let (uuid, _) = self.players.iter().find(|(_, e)| **e == at)?;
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
        let Some(damage) = self.bite_of(id) else {
            return;
        };
        let data = self.player_settings.combat.as_ref();
        let Some(kind) = data.and_then(|d| d.kind("mob_attack")) else {
            return;
        };
        let source = Source::melee(kind, Cause::Mob, position);
        let mut blow = Blow::new(anger.at, source, self.armed(id, damage));
        blow.attacker = Some(id);
        self.strike(blow);
    }
}
