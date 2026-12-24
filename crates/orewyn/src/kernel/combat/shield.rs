//! Blocking with a shield.

use super::damage::Stance;
use super::knockback::{cos, radians, sin};
use super::living::narrow;
use super::source::{DamageTag, DamageType, Source};

/// A shield blocks from this many ticks after it was raised.
pub const BLOCK_DELAY_TICKS: u32 = 5;

/// What a shield did to a hit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShieldBlock {
    /// The damage it took.
    pub blocked: f32,
    /// The durability the shield loses.
    pub item_damage: u32,
    /// Ticks the shield is disabled for (an axe), else 0.
    pub disable_ticks: u32,
    /// A melee attacker is knocked back (only when something got through).
    pub knock_attacker: bool,
}

impl ShieldBlock {
    /// The block for a hit, if a raised shield covers it.
    pub(super) fn resolve(
        kind: &DamageType,
        source: &Source,
        damage: f32,
        stance: &Stance,
    ) -> Option<Self> {
        if stance.raised_shield? < BLOCK_DELAY_TICKS
            || kind.has(DamageTag::BypassesShield)
            || source.piercing
            || damage <= 0.0
            || facing_angle(source.position?, stance) > f64::from(radians(90.0))
        {
            return None;
        }
        // The shield item: base 0, factor 1, so it takes the whole hit.
        let blocked = damage;
        let reacts = source.melee && !kind.has(DamageTag::IsProjectile);
        let disable = if reacts {
            source.disable_blocking_seconds
        } else {
            0.0
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "floor of a non-negative float, as vanilla"
        )]
        let (item_damage, disable_ticks) = (
            if blocked < 3.0 {
                0
            } else {
                (1.0 + blocked).floor() as u32
            },
            (disable * 20.0).round() as u32,
        );
        Some(Self {
            blocked,
            item_damage,
            disable_ticks,
            knock_attacker: reacts && blocked < damage,
        })
    }
}

/// The horizontal angle between where the victim looks and the source.
fn facing_angle(source: [f64; 3], stance: &Stance) -> f64 {
    let yaw = f64::from(radians(stance.head_yaw));
    let (view_x, view_z) = (f64::from(-sin(yaw)), f64::from(cos(yaw)));
    let (dx, dz) = (
        source[0] - stance.position[0],
        source[2] - stance.position[2],
    );
    let length = libm::sqrt(dx * dx + dz * dz);
    // Vanilla normalises a short vector to zero, whose angle is 90 degrees.
    if narrow(length) < 1.0e-5 {
        return std::f64::consts::FRAC_PI_2;
    }
    libm::acos((dx * view_x + dz * view_z) / length)
}
