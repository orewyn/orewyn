//! The mind of a skeleton. It stands, and the item in the first player's hand says what it
//! does: a carrot, hit the player; a potato, hit a cow; a stick of bamboo, shoot the player;
//! a feather, spit at the player;
//! a spider eye, shoot the player with an arrow that poisons and hits harder;
//! a fire charge, a wither skeleton skull or a nether star, shoot the player with a large
//! fireball or a black or a blue wither skull; dragon's breath, shoot a dragon fireball at the
//! player; a breeze rod, shoot the player with the wind charge of a breeze; a shulker shell, shoot a shulker
//! bullet; an ice ball, throw one at the player; wheat, go for nobody.
//! With an empty hand it hits back at whoever hurt it.

use alloc::string::ToString;
use alloc::vec::Vec;

use orewyn::chunks::StatusEffect;
use orewyn::chunks::Vec3;
use orewyn::chunks::mobs::{
    MobAction, MobAttack, MobHit, MobMind, MobPlayer, MobProjectile, MobSenses, MobShot, MobTarget,
    MobWorld,
};

/// The ticks between two attacks.
const BETWEEN: u32 = 30;
/// How near a hit must be, squared.
const REACH: f64 = 2.5 * 2.5;
const SPIDER_EYE: &str = "minecraft:spider_eye";
const FIRE_CHARGE: &str = "minecraft:fire_charge";
const SKULL: &str = "minecraft:wither_skeleton_skull";
const STAR: &str = "minecraft:nether_star";
const BREATH: &str = "minecraft:dragon_breath";
const ROD: &str = "minecraft:breeze_rod";
const SHELL: &str = "minecraft:shulker_shell";
const ICE: &str = "minecraft:ice_ball";

#[derive(Debug, Default)]
pub struct Hunter {
    wait: u32,
}

impl MobMind for Hunter {
    fn tick(&mut self, senses: MobSenses<'_>, _: &mut dyn MobWorld) -> MobAction {
        let player = senses.players.first();
        let held = player.and_then(|p| p.held[0].as_deref());
        let near = |at: Vec3| {
            let (x, y, z) = (
                at.x - senses.feet.x,
                at.y - senses.feet.y,
                at.z - senses.feet.z,
            );
            let far = x * x + y * y + z * z;
            far <= REACH
        };
        let (target, at) = match (held, player) {
            (
                Some(
                    "minecraft:carrot" | "minecraft:bamboo" | "minecraft:feather" | SPIDER_EYE
                    | FIRE_CHARGE | SKULL | STAR | BREATH | ROD | SHELL
                    | ICE,
                ),
                Some(p),
            ) => (MobTarget::Entity(p.id), Some(p.feet)),
            (Some("minecraft:potato"), _) => {
                let cow = senses.near.iter().find(|m| m.kind == "cow");
                cow.map_or((MobTarget::Keep, None), |c| {
                    (MobTarget::Entity(c.id), Some(c.feet))
                })
            }
            (Some("minecraft:wheat"), _) => (MobTarget::Nobody, None),
            _ => senses.hurt_by.map_or((MobTarget::Keep, None), |by| {
                let feet = senses.players.iter().find(|p| p.id == by).map(|p| p.feet);
                (MobTarget::Entity(by), feet)
            }),
        };
        self.wait = self.wait.saturating_sub(1);
        let attack = at.filter(|_| self.wait == 0).and_then(|at| match held {
            Some("minecraft:bamboo") => player.map(|p| shot(p, MobProjectile::Arrow)),
            Some(SPIDER_EYE) => player.map(poisoned),
            Some("minecraft:feather") => player.map(|p| shot(p, MobProjectile::LlamaSpit)),
            // Vanilla's ghast starts its fireball this slowly, and it speeds up.
            Some(FIRE_CHARGE) => player.map(|p| shot_at(p, MobProjectile::LargeFireball, 0.1)),
            Some(SKULL) => player.map(|p| shot_at(p, MobProjectile::WitherSkull, 0.6)),
            Some(STAR) => player.map(|p| shot_at(p, MobProjectile::BlueWitherSkull, 0.6)),
            Some(BREATH) => player.map(|p| shot_at(p, MobProjectile::DragonFireball, 0.6)),
            Some(ROD) => player.map(|p| shot_at(p, MobProjectile::BreezeWindCharge, 0.7)),
            Some(SHELL) => player.map(|p| shot(p, MobProjectile::ShulkerBullet)),
            // Fast enough that its damage is the same wherever it meets them.
            Some(ICE) => player.map(|p| shot_at(p, MobProjectile::IceBall, 2.0)),
            _ => near(at.into()).then(hit),
        });
        if attack.is_some() {
            self.wait = BETWEEN;
        }
        MobAction {
            target,
            attack,
            ..MobAction::facing(senses.yaw)
        }
    }
}

/// A flat shot at the body of `player`.
fn shot(player: &MobPlayer, projectile: MobProjectile) -> MobAttack {
    shot_at(player, projectile, 1.6)
}

fn shot_at(player: &MobPlayer, projectile: MobProjectile, speed: f32) -> MobAttack {
    let [x, _, z] = player.feet.into();
    MobAttack::Shoot(MobShot {
        projectile,
        at: [x, player.eye_y - 0.4, z].into(),
        speed,
        spread: 0.0,
        damage: 0.0,
        effects: Vec::new(),
    })
}

/// An arrow with a poison and 3 more damage for each block a tick.
fn poisoned(player: &MobPlayer) -> MobAttack {
    let mut attack = shot(player, MobProjectile::Arrow);
    if let MobAttack::Shoot(shot) = &mut attack {
        (shot.damage, shot.effects) = (3.0, Vec::from([poison()]));
    }
    attack
}

fn poison() -> StatusEffect {
    StatusEffect {
        name: "poison".to_string(),
        amplifier: 0,
        duration: 100,
    }
}

fn hit() -> MobAttack {
    MobAttack::Hit(MobHit {
        damage: 3.0,
        effects: Vec::from([poison()]),
    })
}
