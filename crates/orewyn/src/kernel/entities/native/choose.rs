//! Whom the minds of a plugin chose for their mobs, and how those attack. Damage, knockback
//! and the flight of projectiles stay the kernel's
//! ([ADR-0691](../../../../../../docs/adr/ADR-0691-the-provider-of-mobs-chooses-targets-and-attacks.md)).

use orewyn_shared::world::mobs::{MAX_HIT_DAMAGE, MAX_HIT_EFFECTS, MobAttack, MobHit, MobTarget};
use uuid::Uuid;

use crate::kernel::combat::{Cause, Difficulty, Source};
use crate::kernel::entities::anger::{AGGRESSIVE, Anger, MOB_FLAGS};
use crate::kernel::melee::{Blow, OnHit};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Effect, EffectInstance, GameMode, MetadataValue};

/// The strongest instant effect of a hit: harming does 768, under [`MAX_HIT_DAMAGE`].
const MAX_INSTANT_AMPLIFIER: u8 = 7;

impl State {
    /// Whether the mobs of a world go only for whom their plugin chooses.
    pub(crate) fn chooses_targets(&self, world: &str) -> bool {
        let mobs = self
            .chunks
            .get(world)
            .and_then(|c| c.providers.mobs.as_ref());
        mobs.is_some_and(|m| m.remote().is_some())
    }

    /// Whether the mob `id` can go for `target`: another living mob of its world, or a
    /// player of it who can be hurt.
    pub(crate) fn may_target(&mut self, id: EntityId, target: EntityId) -> bool {
        let Some(world) = self.entities.all.get(&id).map(|e| e.world().clone()) else {
            return false;
        };
        if id == target {
            return false;
        }
        if !self.members.contains_key(&target) {
            let other = self.entities.all.get(&target);
            return other.is_some_and(|e| *e.world() == world) && self.mob_at(target).is_some();
        }
        self.members.get(&target) == Some(&world)
            && !matches!(
                self.mode_of(target),
                GameMode::Creative | GameMode::Spectator
            )
            && !self.deaths.is_dead(target)
            && self.difficulty_of(&world) != Difficulty::Peaceful
    }

    /// The player or mob that a plugin names by `id`.
    fn named_target(&self, id: u128) -> Option<EntityId> {
        let uuid = Uuid::from_u128(id);
        let player = self.players.get(&uuid).copied();
        player.or_else(|| self.entities.by_uuid.get(&uuid).copied())
    }

    /// Makes the mob `id` go for whom its mind chose.
    pub(super) fn choose_target(&mut self, id: EntityId, target: MobTarget) {
        let at = match target {
            MobTarget::Keep => return,
            MobTarget::Nobody => None,
            MobTarget::Entity(named) => self
                .named_target(named)
                .filter(|&at| self.may_target(id, at)),
        };
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let was = e.anger.is_some();
        e.anger = at.map(|at| Anger {
            at,
            left: 0,
            chosen: true,
        });
        // The arms of a mob that goes for someone are raised.
        if was != at.is_some() {
            let flags = if was { 0 } else { AGGRESSIVE };
            e.describe(vec![(MOB_FLAGS, MetadataValue::Byte(flags))]);
        }
    }

    /// Does what the attack of the mob `id` does.
    pub(super) fn mob_attack(&mut self, id: EntityId, attack: MobAttack) {
        match attack {
            MobAttack::Bite => self.mob_bite(id),
            MobAttack::Hit(hit) => self.mob_hit(id, hit),
            MobAttack::Shoot(shot) => self.mob_shoot(id, shot),
        }
    }

    /// A hit of the plugin's damage on whom the mob `id` goes for.
    fn mob_hit(&mut self, id: EntityId, hit: MobHit) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let (Some(anger), position) = (e.anger, e.position) else {
            return;
        };
        if !(0.0..=MAX_HIT_DAMAGE).contains(&hit.damage) {
            return;
        }
        let data = self.player_settings.combat.as_ref();
        let Some(kind) = data.and_then(|d| d.kind("mob_attack")) else {
            return;
        };
        let effects = hit.effects.into_iter().take(MAX_HIT_EFFECTS);
        let effects: Vec<EffectInstance> = effects
            .filter_map(|given| {
                let effect = Effect::from_name(&given.name)?;
                (given.duration != 0).then(|| {
                    let most = if effect.is_instant() {
                        MAX_INSTANT_AMPLIFIER
                    } else {
                        u8::MAX
                    };
                    let amplifier = given.amplifier.min(most);
                    EffectInstance::new(effect, amplifier, given.duration.max(-1))
                })
            })
            .collect();
        // A hit that does no damage only gives its effects.
        if hit.damage <= 0.0 {
            return self.affect_all(anger.at, Some(id), position, effects);
        }
        let source = Source::melee(kind, Cause::Mob, position);
        let mut blow = Blow::new(anger.at, source, hit.damage);
        blow.attacker = Some(id);
        blow.on_hit = OnHit {
            effects,
            from: position,
            ..OnHit::default()
        };
        self.strike(blow);
    }
}
