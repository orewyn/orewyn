//! The fireball of a ghast and the skulls of a wither, as vanilla's `LargeFireball` and
//! `WitherSkull`: they hurt what they meet and explode, and a player's hit turns a fireball
//! back ([ADR-2875](../../../../docs/adr/ADR-2875-ghast-fireballs-and-wither-skulls.md)).

use orewyn_shared::world::game_rules::{MOB_EXPLOSION_DROP_DECAY, MOB_GRIEFING};
use orewyn_shared::world::physics::Aabb;

use super::launch::way_of;
use super::{Shot, Thrown};
use crate::kernel::explosion::{Blast, ToBlocks};
use crate::kernel::melee::{OnHit, Projectile};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Harm;
use crate::model::{Difficulty, Effect, EffectInstance, GameMode, SoundCategory};

const FIREBALL_DAMAGE: f32 = 6.0;
const SKULL_DAMAGE: f32 = 8.0;
/// What a skull that nobody shot does.
const UNOWNED_SKULL_DAMAGE: f32 = 5.0;
/// What a wither heals when its skull kills.
const HEALS: f32 = 5.0;
/// The strength of both explosions.
const RADIUS: f32 = 1.0;
/// The box of a fireball, and how much a client grows it for a click.
const SIZE: f64 = 1.0;
const PICK: f64 = 1.0;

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

    /// Whether an attack of `player` reaches a projectile of the box `body` in `world`.
    pub(super) fn may_strike_shot(&mut self, player: EntityId, world: &str, body: Aabb) -> bool {
        self.members.get(&player).is_some_and(|w| w == world)
            && self.mode_of(player) != GameMode::Spectator
            && !self.deaths.is_dead(player)
            && self.attack_reaches(player, body)
    }

    /// The attack packet of a player on a large fireball, which sends it the way the player
    /// looks, as that player's own. `false` if `target` is none.
    pub(crate) fn deflect_fireball(&mut self, player: EntityId, target: EntityId) -> bool {
        let Some(e) = self.entities.all.get(&target) else {
            return false;
        };
        let shot = e.shot.as_ref();
        if shot.is_none_or(|s| s.kind != Thrown::LargeFireball) {
            return false;
        }
        let (world, position) = (e.world().clone(), e.position);
        let body = Aabb::of_entity(position, SIZE, SIZE).shrunk(-PICK);
        let may = self.may_strike_shot(player, &world, body);
        let at = self.activity.positions.get(&player).copied();
        let Some(at) = at.filter(|_| may) else {
            return true;
        };
        let thrower = self.uuid_of(player);
        let Some(e) = self.entities.all.get_mut(&target) else {
            return true;
        };
        // One whose hit waits for the plugins is past turning.
        let Some(shot) = e.shot.as_mut().filter(|s| !s.wait.waiting) else {
            return true;
        };
        let velocity = way_of(at.yaw, at.pitch, 0.0);
        shot.flight.velocity = velocity;
        (shot.owner, shot.thrower, shot.left_owner) = (Some(player), thrower, false);
        shot.wait.passed.clear();
        (e.velocity, e.pushed) = (velocity, true);
        let sound = "entity.player.attack.nodamage";
        self.sound_near(&world, position, sound, SoundCategory::Player, (1.0, 1.0));
        true
    }
}
