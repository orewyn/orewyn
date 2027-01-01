//! Whom a mob of a plugin goes for and how it attacks. The core keeps damage, knockback and
//! the flight of projectiles
//! ([ADR-0691](https://github.com/orewyn/orewyn/blob/main/docs/adr/ADR-0691-the-provider-of-mobs-chooses-targets-and-attacks.md)).

use crate::world::Vec3;
use alloc::string::String;
use alloc::vec::Vec;

use crate::world::StatusEffect;

/// The most mobs of other types that a mob is told of.
pub const MOBS_NEAR: usize = 8;
/// The most effects of one hit. More are left out.
pub const MAX_HIT_EFFECTS: usize = 8;
/// The most damage of one hit.
pub const MAX_HIT_DAMAGE: f32 = 1024.0;
/// The fastest shot, in blocks a tick. A crossbow shoots at 3.15.
pub const MAX_SHOT_SPEED: f32 = 4.0;
/// The widest spread of a shot, as vanilla's inaccuracy. A skeleton has up to 14.
pub const MAX_SHOT_SPREAD: f32 = 64.0;
/// The least that a shot adds to the damage of an arrow: it takes away all of it.
pub const MIN_SHOT_DAMAGE: f32 = -2.0;

/// A mob of another type near a mob.
#[derive(Debug, Clone, PartialEq)]
pub struct MobNear {
    /// Tells the mobs apart, and names one for [`MobTarget::Entity`].
    pub id: u128,
    /// Its type, without `minecraft:`.
    pub kind: String,
    /// Where its feet are.
    pub feet: Vec3,
    /// It is in love, so it can be the `mate` of a baby.
    pub in_love: bool,
}

/// Whom a mob goes for from now on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MobTarget {
    /// Whom it went for before.
    #[default]
    Keep,
    /// Nobody.
    Nobody,
    /// The player or mob of this ID. One that cannot be attacked, such as a player in
    /// creative mode, leaves the mob with nobody.
    Entity(u128),
}

/// How a mob attacks in one tick.
#[derive(Debug, Clone, PartialEq)]
pub enum MobAttack {
    /// It hits whom it goes for with the attack damage of its type.
    Bite,
    /// It hits whom it goes for. The mind says when the target is in reach.
    Hit(MobHit),
    /// It shoots.
    Shoot(MobShot),
}

/// The blow of one hit.
#[derive(Debug, Clone, PartialEq)]
pub struct MobHit {
    /// The damage before difficulty and armour, at most [`MAX_HIT_DAMAGE`].
    pub damage: f32,
    /// What the hit gives, when it counts. At most [`MAX_HIT_EFFECTS`].
    pub effects: Vec<StatusEffect>,
}

/// What a mob can shoot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobProjectile {
    /// An arrow that nobody can pick up.
    Arrow,
    /// A snowball.
    Snowball,
    /// The fireball of a blaze.
    SmallFireball,
    /// The spit of a llama.
    LlamaSpit,
    /// A trident, as a drowned throws it. Nobody can pick it up.
    Trident,
    /// The fireball of a ghast, which explodes. A player's hit turns it back.
    LargeFireball,
    /// The skull of a wither, which explodes and gives the Wither effect.
    WitherSkull,
    /// The blue skull of a wither: slower, and it breaks almost every block.
    BlueWitherSkull,
    /// The fireball of the ender dragon, which leaves a cloud of its breath that harms.
    DragonFireball,
    /// The wind charge of a breeze, which pushes further than a player's.
    BreezeWindCharge,
    /// The bullet of a shulker. It follows whom the mob goes for and gives Levitation. A
    /// mob that goes for nobody shoots none. It takes no account of where the shot aims,
    /// nor of its speed and spread.
    ShulkerBullet,
    /// An ice ball, which hurts by how fast it flies: its speed times 1.3, rounded up.
    IceBall,
}

/// One shot from the eyes of a mob. A mob shoots at most once in 5 ticks. A shot before that
/// is dropped.
#[derive(Debug, Clone, PartialEq)]
pub struct MobShot {
    /// What it shoots.
    pub projectile: MobProjectile,
    /// The point that it aims at. Aim higher than the target for the fall of an arrow.
    pub at: Vec3,
    /// The speed, in blocks a tick, over 0 and at most [`MAX_SHOT_SPEED`].
    pub speed: f32,
    /// The scatter, as vanilla's inaccuracy: 0 is exact. At most [`MAX_SHOT_SPREAD`].
    pub spread: f32,
    /// What an arrow adds to its damage of 2 for each block a tick of its speed, from
    /// [`MIN_SHOT_DAMAGE`] to [`MAX_HIT_DAMAGE`]. Other projectiles ignore it.
    pub damage: f32,
    /// What an arrow gives whom it hurts, as a tipped arrow does, at most
    /// [`MAX_HIT_EFFECTS`]. Other projectiles ignore it.
    pub effects: Vec<StatusEffect>,
}

impl MobShot {
    /// Whether every number is one that a shot can have.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        <[f64; 3]>::from(self.at).iter().all(|v| v.is_finite())
            && self.speed > 0.0
            && self.speed <= MAX_SHOT_SPEED
            && (0.0..=MAX_SHOT_SPREAD).contains(&self.spread)
            && (MIN_SHOT_DAMAGE..=MAX_HIT_DAMAGE).contains(&self.damage)
            && self.effects.len() <= MAX_HIT_EFFECTS
    }
}
