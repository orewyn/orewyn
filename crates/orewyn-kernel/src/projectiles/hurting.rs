//! The fireball of a ghast and the skulls of a wither, as vanilla's `LargeFireball` and
//! `WitherSkull`: they hurt what they meet and explode
//! ([ADR-2875](../../../../docs/adr/ADR-2875-ghast-fireballs-and-wither-skulls.md)).

use orewyn_shared::world::game_rules::{MOB_EXPLOSION_DROP_DECAY, MOB_GRIEFING};

use super::{Shot, Thrown};
use crate::kernel::explosion::{Blast, ToBlocks};
use crate::kernel::melee::{OnHit, Projectile};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Harm;
use crate::model::{Difficulty, Effect, EffectInstance};

const FIREBALL_DAMAGE: f32 = 6.0;
const SKULL_DAMAGE: f32 = 8.0;
/// What a skull that nobody shot does.
const UNOWNED_SKULL_DAMAGE: f32 = 5.0;
/// What a wither heals when its skull kills.
const HEALS: f32 = 5.0;
/// The strength of both explosions.
const RADIUS: f32 = 1.0;

/// The Wither II that a skull gives, which only the two harder difficulties do.
fn wither(difficulty: Difficulty) -> Vec<EffectInstance> {
    let seconds = match difficulty {
        Difficulty::Normal => 10,
        Difficulty::Hard => 40,
        Difficulty::Peaceful | Difficulty::Easy => return Vec::new(),
    };
    vec![EffectInstance::new(Effect::Wither, 1, seconds * 20)]
}

impl State {
    /// Hurts `target`, if the shot met one, and explodes where the shot is.
    pub(super) fn hurting_hit(&mut self, id: EntityId, shot: &Shot, target: Option<EntityId>) {
        let Some(world) = self.entities.all.get(&id).map(|e| e.world().clone()) else {
            return;
        };
        self.remove_entity(id);
        if let Some(target) = target {
            self.hurting_blow(&world, shot, target);
        }
        self.hurting_explodes(&world, shot.flight.position, shot);
    }

    fn hurting_blow(&mut self, world: &str, shot: &Shot, target: EntityId) {
        let fireball = shot.kind == Thrown::LargeFireball;
        let (kind, amount) = match (fireball, shot.owner) {
            (true, Some(_)) => ("fireball", FIREBALL_DAMAGE),
            (true, None) => ("unattributed_fireball", FIREBALL_DAMAGE),
            (false, Some(_)) => ("wither_skull", SKULL_DAMAGE),
            (false, None) => ("magic", UNOWNED_SKULL_DAMAGE),
        };
        let blow = Projectile {
            attacker: shot.owner,
            direct: Some(shot.kind.entity()),
            velocity: shot.flight.velocity,
            kind,
            amount,
            knocks_back: true,
            shove: None,
        };
        let on_hit = if fireball {
            OnHit::default()
        } else {
            OnHit {
                effects: wither(self.difficulty_of(world)),
                heals: HEALS,
                ..OnHit::default()
            }
        };
        self.projectile_hit_then(target, &blow, on_hit);
        // A fireball burns, so it sets off a TNT cart.
        let harm = Harm {
            ignites: fireball,
            ..Harm::hit(amount, shot.owner)
        };
        self.harm_vehicle(world, target, harm);
        self.hit_crystal(world, target, shot.owner);
    }

    /// The explosion at `center`, which takes blocks only while `mob_griefing` is on.
    pub(super) fn hurting_explodes(&mut self, world: &str, center: [f64; 3], shot: &Shot) {
        let rules = self.rules_of(world);
        let griefs = rules.bool(MOB_GRIEFING);
        let player = shot.owner.filter(|o| self.members.contains_key(o));
        let blast = Blast {
            center,
            radius: RADIUS,
            decay: rules.bool(MOB_EXPLOSION_DROP_DECAY),
            owner: player,
            mob: shot.owner.filter(|_| player.is_none()),
            entity: Some(shot.kind.entity()),
            respawn_point: false,
            spares_rails: false,
            to_blocks: ToBlocks {
                sets_fire: griefs && shot.kind == Thrown::LargeFireball,
                keeps_blocks: !griefs,
                withers: shot.kind == Thrown::BlueWitherSkull,
            },
        };
        self.explode(world, blast);
    }
}
