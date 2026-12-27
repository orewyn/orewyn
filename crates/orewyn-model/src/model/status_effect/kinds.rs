//! The status effects of vanilla, in the order of its `mob_effect` registry.

use serde::{Deserialize, Serialize};

macro_rules! effects {
    ($($variant:ident = ($name:literal, $color:literal),)*) => {
        /// A status effect. Its discriminant is its ID in the registry.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum Effect {
            $(#[doc = concat!("`minecraft:", $name, "`.")] $variant,)*
        }

        impl Effect {
            /// Every effect, by its ID.
            pub const ALL: &[Self] = &[$(Self::$variant,)*];

            /// The name without `minecraft:`.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)*
                }
            }

            /// The RGB colour of its particles.
            #[must_use]
            pub const fn color(self) -> u32 {
                match self {
                    $(Self::$variant => $color,)*
                }
            }
        }
    };
}

effects! {
    Speed = ("speed", 0x33_ebff),
    Slowness = ("slowness", 0x8b_afe0),
    Haste = ("haste", 0xd9_c043),
    MiningFatigue = ("mining_fatigue", 0x4a_4217),
    Strength = ("strength", 0xff_c700),
    InstantHealth = ("instant_health", 0xf8_2423),
    InstantDamage = ("instant_damage", 0xa9_656a),
    JumpBoost = ("jump_boost", 0xfd_ff84),
    Nausea = ("nausea", 0x55_1d4a),
    Regeneration = ("regeneration", 0xcd_5cab),
    Resistance = ("resistance", 0x91_46f0),
    FireResistance = ("fire_resistance", 0xff_9900),
    WaterBreathing = ("water_breathing", 0x98_dac0),
    Invisibility = ("invisibility", 0xf6_f6f6),
    Blindness = ("blindness", 0x1f_1f23),
    NightVision = ("night_vision", 0xc2_ff66),
    Hunger = ("hunger", 0x58_7653),
    Weakness = ("weakness", 0x48_4d48),
    Poison = ("poison", 0x87_a363),
    Wither = ("wither", 0x73_6156),
    HealthBoost = ("health_boost", 0xf8_7d23),
    Absorption = ("absorption", 0x25_52a5),
    Saturation = ("saturation", 0xf8_2423),
    Glowing = ("glowing", 0x94_a061),
    Levitation = ("levitation", 0xce_ffff),
    Luck = ("luck", 0x59_c106),
    Unluck = ("unluck", 0xc0_a44d),
    SlowFalling = ("slow_falling", 0xf3_cfb9),
    ConduitPower = ("conduit_power", 0x1d_c2d1),
    DolphinsGrace = ("dolphins_grace", 0x88_a3be),
    BadOmen = ("bad_omen", 0x0b_6138),
    HeroOfTheVillage = ("hero_of_the_village", 0x44_ff44),
    Darkness = ("darkness", 0x29_2721),
    TrialOmen = ("trial_omen", 0x16_a6a6),
    RaidOmen = ("raid_omen", 0xde_4058),
    WindCharged = ("wind_charged", 0xbd_c9ff),
    Weaving = ("weaving", 0x78_695a),
    Oozing = ("oozing", 0x99_ffa3),
    Infested = ("infested", 0x8c_9b8c),
    BreathOfTheNautilus = ("breath_of_the_nautilus", 0x00_ffee),
    Freezing = ("freezing", 0x9e_eeee),
}

impl Effect {
    /// The effect with this name, with or without `minecraft:`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        Self::ALL.iter().copied().find(|e| e.name() == name)
    }

    /// Whether it acts once, at the moment it is given.
    #[must_use]
    pub const fn is_instant(self) -> bool {
        matches!(
            self,
            Self::InstantHealth | Self::InstantDamage | Self::Saturation
        )
    }

    /// The bit of the effect in a set of effects.
    #[must_use]
    pub const fn bit(self) -> u64 {
        1 << self as u8
    }
}
