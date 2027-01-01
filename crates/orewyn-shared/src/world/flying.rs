//! What a chunk holds of the entities that are in the air or hang there: projectiles and the
//! clouds of lingering potions.

use super::{SavedEffect, Vec3};
use crate::world::prelude::{String, Vec};

/// What a projectile keeps, as vanilla's `Projectile` and its kin.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SavedShot {
    /// Who threw it, as vanilla's `Owner`.
    pub owner: Option<[u8; 16]>,
    /// It has been clear of its thrower, as vanilla's `LeftOwner`.
    pub left_owner: bool,
    /// The stack as network NBT, as `Item` of a thrown thing and `item` of an arrow. It is empty
    /// for none.
    pub item: Vec<u8>,
    /// A wither skull is the blue one, as vanilla's `dangerous`.
    pub dangerous: bool,
    /// What only arrows and tridents keep.
    pub arrow: Option<SavedArrow>,
    /// What only firework rockets keep.
    pub rocket: Option<SavedRocket>,
    /// What only shulker bullets keep.
    pub bullet: Option<SavedBullet>,
}

/// The way of a shulker bullet, as vanilla's `ShulkerBullet`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SavedBullet {
    /// Whom it is after, as `Target`. It falls without one.
    pub target: Option<[u8; 16]>,
    /// The velocity that it works towards, as `TXD`, `TYD` and `TZD`.
    pub heading: Vec3,
    /// The side that it goes to, as `Dir`: 0 (down) to 5 (east).
    pub side: Option<u8>,
    /// The ticks until it picks a way anew, as `Steps`.
    pub steps: u32,
}

/// By the bits of the numbers.
impl PartialEq for SavedBullet {
    fn eq(&self, other: &Self) -> bool {
        (self.target, self.side, self.steps) == (other.target, other.side, other.steps)
            && <[f64; 3]>::from(self.heading).map(f64::to_bits)
                == <[f64; 3]>::from(other.heading).map(f64::to_bits)
    }
}

impl Eq for SavedBullet {}

/// What an arrow or a trident keeps, as vanilla's `AbstractArrow` and `ThrownTrident`.
#[derive(Debug, Clone, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the flags that vanilla saves"
)]
pub struct SavedArrow {
    /// It sticks in a block, as vanilla does.
    pub in_ground: bool,
    /// Ticks that it has stuck, as `life`.
    pub life: u16,
    /// Ticks until it can be picked up, as `shake`.
    pub shake: u8,
    /// Whether picking it up gives `item`, as `pickup` of 1.
    pub pickup: bool,
    /// The damage for each block of speed a tick, as `damage`.
    pub damage: f64,
    /// Shot with a bow drawn to the end, as `crit`.
    pub critical: bool,
    /// The entities that it flies through, as vanilla does.
    pub pierce: u8,
    /// It has done its damage, as `DealtDamage`.
    pub spent: bool,
    /// It burns, as `Fire` above 0.
    pub burning: bool,
    /// Shot from a crossbow, which its hit sounds of.
    pub crossbow: bool,
    /// What the weapon shot it with, as vanilla's `weapon`, as network NBT. It is empty for one of
    /// Orewyn, which keeps the three values below instead.
    pub weapon: Vec<u8>,
    /// The push that Punch adds.
    pub knockback: f32,
    /// A trident that calls lightning.
    pub channeling: bool,
    /// How fast a trident comes back.
    pub loyalty: u8,
}

/// By the bits of the numbers.
impl PartialEq for SavedArrow {
    fn eq(&self, other: &Self) -> bool {
        let flags = |a: &Self| {
            [
                a.in_ground,
                a.pickup,
                a.critical,
                a.spent,
                a.burning,
                a.crossbow,
                a.channeling,
            ]
        };
        flags(self) == flags(other)
            && (
                self.life,
                self.shake,
                self.pierce,
                self.loyalty,
                &self.weapon,
            ) == (
                other.life,
                other.shake,
                other.pierce,
                other.loyalty,
                &other.weapon,
            )
            && self.damage.to_bits() == other.damage.to_bits()
            && self.knockback.to_bits() == other.knockback.to_bits()
    }
}

impl Eq for SavedArrow {}

/// What a firework rocket keeps, as vanilla's `FireworkRocketEntity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SavedRocket {
    /// Ticks that it has burnt, as `Life`.
    pub life: u32,
    /// The most that it burns, as `LifeTime`.
    pub lifetime: u32,
    /// Shot out of a crossbow, as `ShotAtAngle`.
    pub angled: bool,
}

/// What an area effect cloud keeps, as vanilla's `AreaEffectCloud`.
#[derive(Debug, Clone, Default)]
pub struct SavedCloud {
    /// Who threw what left it, as `Owner`.
    pub owner: Option<[u8; 16]>,
    /// Ticks that it has been simulated, as `Age`.
    pub age: u32,
    /// The age at which it starts to give its effects, as `WaitTime`.
    pub wait: u32,
    /// Ticks that it lasts after the wait, as `Duration`, where -1 never ends.
    pub duration: i32,
    /// Ticks until it affects one again, as `ReapplicationDelay`.
    pub again: u32,
    /// As `Radius`.
    pub radius: f32,
    /// As `RadiusPerTick`.
    pub radius_per_tick: f32,
    /// What it gains each time that it affects one, as `RadiusOnUse`.
    pub radius_on_use: f32,
    /// The potion of `potion_contents`, such as `minecraft:swiftness`.
    pub potion: Option<String>,
    /// The `custom_effects` of `potion_contents`.
    pub effects: Vec<SavedEffect>,
    /// The `custom_color` of `potion_contents`.
    pub color: Option<u32>,
    /// What the durations are multiplied by, as `potion_duration_scale`.
    pub scale: f32,
    /// It shows the breath of a dragon, as a `custom_particle` of `minecraft:dragon_breath`.
    pub breath: bool,
}

/// By the bits of the numbers.
impl PartialEq for SavedCloud {
    fn eq(&self, other: &Self) -> bool {
        let numbers =
            |c: &Self| [c.radius, c.radius_per_tick, c.radius_on_use, c.scale].map(f32::to_bits);
        numbers(self) == numbers(other)
            && (self.owner, self.age, self.wait, self.duration, self.again)
                == (
                    other.owner,
                    other.age,
                    other.wait,
                    other.duration,
                    other.again,
                )
            && (&self.potion, &self.effects, self.color, self.breath)
                == (&other.potion, &other.effects, other.color, other.breath)
    }
}

impl Eq for SavedCloud {}
