//! What a potion or a tipped arrow does to one player or mob that it reaches.

use orewyn_shared::world::physics::Aabb;

use crate::kernel::entities::wounds::mob_size;
use crate::kernel::melee::Projectile;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::EffectInstance;

impl State {
    /// Gives an effect to a player or a mob.
    pub(super) fn affect(&mut self, target: EntityId, effect: EffectInstance) {
        if self.members.contains_key(&target) {
            self.give_effect_to(target, effect);
        } else {
            self.give_mob_effect(target, effect);
        }
    }

    /// The mobs that can be hurt whose box is within reach, with it.
    pub(super) fn mobs_around(&mut self, world: &str, reach: &Aabb) -> Vec<(EntityId, Aabb)> {
        let near = self.entities.all.near(world, reach).into_iter();
        near.filter_map(|id| {
            let e = self.entities.all.get(&id)?;
            let (width, height) = mob_size(e)?;
            let body = Aabb::of_entity(e.position.into(), width, height);
            let hurtable = reach.intersects(&body) && self.mob_at(id).is_some();
            hurtable.then_some((id, body))
        })
        .collect()
    }

    /// Gives each effect of a hit by `owner` from `from`, until the target dies.
    pub(crate) fn affect_all(
        &mut self,
        target: EntityId,
        owner: Option<EntityId>,
        from: [f64; 3],
        effects: Vec<EffectInstance>,
    ) {
        for effect in effects {
            if self.deaths.is_dead(target) {
                return;
            }
            if effect.effect.is_instant() {
                self.instant(target, owner, from, &effect, 1.0);
            } else {
                self.affect(target, effect);
            }
        }
    }

    /// An instant effect of a potion at `from`, at `scale` of its strength.
    pub(crate) fn instant(
        &mut self,
        player: EntityId,
        owner: Option<EntityId>,
        from: [f64; 3],
        effect: &EffectInstance,
        scale: f64,
    ) {
        use crate::kernel::combat::EffectAction;
        let mob = self.mob_at(player).map(|m| m.living);
        let is_mob = mob.is_some();
        // A mob that died of an earlier effect is no player either.
        if !is_mob && !self.members.contains_key(&player) {
            return;
        }
        let action = if let Some(living) = mob {
            living.instant_effect(effect.effect, effect.amplifier, Some(scale))
        } else {
            let living = self.living(player);
            living.instant_effect(effect.effect, effect.amplifier, Some(scale))
        };
        match action {
            Some(EffectAction::Heal(amount)) if is_mob => self.heal_mob(player, amount),
            Some(EffectAction::Heal(amount)) => self.living(player).heal(amount),
            Some(EffectAction::Feed(points)) if !is_mob => {
                self.fighter(player).hunger.food.eat(points, 1.0);
            }
            Some(EffectAction::Magic(amount)) => {
                let at = self.feet_of(player).unwrap_or(from);
                let hurt = Projectile {
                    attacker: owner,
                    // `ponytail:` a lingering cloud reads as the potion. No table tells them
                    // apart; upgrade path: pass the entity of the effect.
                    direct: Some("splash_potion"),
                    // The knockback is away from where the potion is.
                    velocity: [at[0] - from[0], 0.0, at[2] - from[2]],
                    kind: "indirect_magic",
                    amount,
                    knocks_back: false,
                    shove: None,
                };
                self.projectile_hit(player, &hurt);
            }
            _ => {}
        }
    }
}
