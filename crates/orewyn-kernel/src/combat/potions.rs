//! The potions of vanilla, and how much of a thrown one reaches a
//! target.

use orewyn_shared::world::StatusEffect;
use orewyn_shared::world::physics::Aabb;

use crate::model::item::PotionContents;
use crate::model::{Effect, EffectInstance, INFINITE};

/// The colour of a potion without a visible effect, as `0xRRGGBB`.
const BASE_COLOR: u32 = 0x38_5dc6;
const OPAQUE: u32 = 0xff00_0000;
/// How far a splash reaches.
const REACH: f64 = 4.0;
/// An effect of a splash that would end within this many ticks is not given.
const TOO_SHORT: i32 = 20;

/// The strongest instant effect that a mind asks for: harming does 768, under the most damage
/// of a hit.
const MAX_INSTANT_AMPLIFIER: u8 = 7;

/// The effect that a mind asked for. `None` for one that there is not, or that lasts no time.
#[must_use]
pub fn asked_effect(given: &StatusEffect) -> Option<EffectInstance> {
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
}

/// A potion: its effects as (effect, amplifier, ticks).
type Row = (&'static str, &'static [(Effect, u8, i32)]);

use Effect::{
    FireResistance, Freezing, Infested, InstantDamage, InstantHealth, Invisibility, JumpBoost,
    Luck, NightVision, Oozing, Poison, Regeneration, Resistance, SlowFalling, Slowness, Speed,
    Strength, WaterBreathing, Weakness, Weaving, WindCharged,
};

/// Every potion that has an effect.
const POTIONS: &[Row] = &[
    ("night_vision", &[(NightVision, 0, 3600)]),
    ("long_night_vision", &[(NightVision, 0, 9600)]),
    ("invisibility", &[(Invisibility, 0, 3600)]),
    ("long_invisibility", &[(Invisibility, 0, 9600)]),
    ("leaping", &[(JumpBoost, 0, 3600)]),
    ("long_leaping", &[(JumpBoost, 0, 9600)]),
    ("strong_leaping", &[(JumpBoost, 1, 1800)]),
    ("fire_resistance", &[(FireResistance, 0, 3600)]),
    ("long_fire_resistance", &[(FireResistance, 0, 9600)]),
    ("swiftness", &[(Speed, 0, 3600)]),
    ("long_swiftness", &[(Speed, 0, 9600)]),
    ("strong_swiftness", &[(Speed, 1, 1800)]),
    ("slowness", &[(Slowness, 0, 1800)]),
    ("long_slowness", &[(Slowness, 0, 4800)]),
    ("strong_slowness", &[(Slowness, 3, 400)]),
    ("turtle_master", &[(Slowness, 3, 400), (Resistance, 2, 400)]),
    (
        "long_turtle_master",
        &[(Slowness, 3, 800), (Resistance, 2, 800)],
    ),
    (
        "strong_turtle_master",
        &[(Slowness, 5, 400), (Resistance, 3, 400)],
    ),
    ("water_breathing", &[(WaterBreathing, 0, 3600)]),
    ("long_water_breathing", &[(WaterBreathing, 0, 9600)]),
    ("healing", &[(InstantHealth, 0, 1)]),
    ("strong_healing", &[(InstantHealth, 1, 1)]),
    ("harming", &[(InstantDamage, 0, 1)]),
    ("strong_harming", &[(InstantDamage, 1, 1)]),
    ("poison", &[(Poison, 0, 900)]),
    ("long_poison", &[(Poison, 0, 1800)]),
    ("strong_poison", &[(Poison, 1, 432)]),
    ("regeneration", &[(Regeneration, 0, 900)]),
    ("long_regeneration", &[(Regeneration, 0, 1800)]),
    ("strong_regeneration", &[(Regeneration, 1, 450)]),
    ("strength", &[(Strength, 0, 3600)]),
    ("long_strength", &[(Strength, 0, 9600)]),
    ("strong_strength", &[(Strength, 1, 1800)]),
    ("weakness", &[(Weakness, 0, 1800)]),
    ("long_weakness", &[(Weakness, 0, 4800)]),
    ("luck", &[(Luck, 0, 6000)]),
    ("slow_falling", &[(SlowFalling, 0, 1800)]),
    ("long_slow_falling", &[(SlowFalling, 0, 4800)]),
    ("wind_charged", &[(WindCharged, 0, 3600)]),
    ("weaving", &[(Weaving, 0, 3600)]),
    ("oozing", &[(Oozing, 0, 3600)]),
    ("infested", &[(Infested, 0, 3600)]),
    ("freezing", &[(Freezing, 0, 900)]),
    ("long_freezing", &[(Freezing, 0, 1800)]),
];

/// What a thrown potion does.
#[derive(Debug, Clone, PartialEq)]
pub struct Potion {
    /// The effects of the potion, then the custom ones.
    pub effects: Vec<EffectInstance>,
    /// The colour of its particles, as `0xAARRGGBB`.
    pub color: u32,
    /// What durations are multiplied by.
    pub duration_scale: f32,
    /// The potion itself has an instant effect, which its burst shows.
    pub instant: bool,
    water: bool,
}

impl Potion {
    /// What a tipped arrow of the effects that a mind asked for holds. `None` without one
    /// that there is.
    #[must_use]
    pub fn asked(given: &[StatusEffect]) -> Option<Box<Self>> {
        let contents = PotionContents {
            custom_effects: given.iter().filter_map(asked_effect).collect(),
            ..PotionContents::default()
        };
        let potion = Self::of(contents, 1.0);
        (!potion.effects.is_empty()).then(|| Box::new(potion))
    }

    /// The potion that `contents` holds, on an item whose own duration scale is `scale`.
    #[must_use]
    pub fn of(contents: PotionContents, scale: f32) -> Self {
        let name = contents
            .potion
            .as_deref()
            .map(|n| n.strip_prefix("minecraft:").unwrap_or(n));
        let row = name.and_then(|n| POTIONS.iter().find(|r| r.0 == n));
        let of_potion = row.map_or(&[][..], |r| r.1);
        let instant = of_potion.iter().any(|(e, ..)| e.is_instant());
        let water = name == Some("water") && contents.custom_effects.is_empty();
        let mut effects: Vec<EffectInstance> = of_potion
            .iter()
            .map(|&(effect, amplifier, ticks)| EffectInstance::new(effect, amplifier, ticks))
            .collect();
        effects.extend(contents.custom_effects);
        let color = contents
            .custom_color
            .unwrap_or_else(|| OPAQUE | mixed(&effects).unwrap_or(BASE_COLOR));
        Self {
            effects,
            color,
            duration_scale: contents.duration_scale.unwrap_or(scale),
            instant,
            water,
        }
    }

    /// A water bottle, which puts fires out.
    #[must_use]
    pub const fn is_water(&self) -> bool {
        self.water
    }

    /// The effects as a drinker or a cloud gets them: at least a tick long, after the
    /// duration scale.
    #[must_use]
    pub fn scaled_effects(&self) -> Vec<EffectInstance> {
        let mut effects = self.effects.clone();
        for effect in &mut effects {
            if effect.duration != INFINITE && effect.duration != 0 {
                #[expect(
                    clippy::cast_precision_loss,
                    clippy::cast_possible_truncation,
                    reason = "vanilla's float arithmetic"
                )]
                let scaled = (effect.duration as f32 * self.duration_scale).floor() as i32;
                effect.duration = scaled.max(1);
            }
        }
        effects
    }
}

/// The colour of the visible effects, weighted by their levels.
fn mixed(effects: &[EffectInstance]) -> Option<u32> {
    let (mut sum, mut weight) = ([0_u32; 3], 0_u32);
    for effect in effects.iter().filter(|e| e.particles) {
        let level = u32::from(effect.amplifier) + 1;
        let color = effect.effect.color();
        for (channel, shift) in sum.iter_mut().zip([16, 8, 0]) {
            *channel += level * ((color >> shift) & 0xff);
        }
        weight += level;
    }
    (weight > 0).then(|| {
        let [r, g, b] = sum.map(|c| c / weight);
        r << 16 | g << 8 | b
    })
}

/// The share of a splash that a target gets, from the box of the potion where it burst and
/// the box of the target grown by `margin`; `None` out of reach.
#[must_use]
pub fn splash_scale(potion: &Aabb, target: &Aabb, margin: f64) -> Option<f64> {
    let grown = target.shrunk(-margin);
    let [grown_min, grown_max] = [grown.min, grown.max].map(<[f64; 3]>::from);
    let [potion_min, potion_max] = [potion.min, potion.max].map(<[f64; 3]>::from);
    let squared: f64 = (0..3)
        .map(|a| {
            let below = grown_min.get(a).zip(potion_max.get(a));
            let above = potion_min.get(a).zip(grown_max.get(a));
            let gap = |ends: Option<(&f64, &f64)>| ends.map_or(0.0, |(lo, hi)| lo - hi);
            gap(below).max(gap(above)).max(0.0).powi(2)
        })
        .sum();
    (squared < REACH * REACH).then(|| 1.0 - squared.sqrt() / REACH)
}

/// The ticks that a splash of `scale` gives of an effect of `duration`; `None` when it would
/// be over at once.
#[must_use]
pub fn splash_duration(duration: i32, scale: f64, duration_scale: f32) -> Option<i32> {
    if duration == INFINITE || duration == 0 {
        return (duration == INFINITE).then_some(INFINITE);
    }
    #[expect(clippy::cast_possible_truncation, reason = "Java's cast to int")]
    let ticks = (scale * f64::from(duration) * f64::from(duration_scale) + 0.5) as i32;
    (ticks > TOO_SHORT).then_some(ticks)
}
