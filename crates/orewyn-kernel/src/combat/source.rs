//! Damage sources and the damage types of the data.

pub use crate::model::Difficulty;

/// A damage type, as an index into [`crate::kernel::combat::CombatData`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(test, derive(Default))]
pub struct DamageKind(pub(super) u16);

macro_rules! tags {
    ($($(#[$doc:meta])* $variant:ident => $name:literal,)*) => {
        /// A damage type tag that a combat rule reads.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum DamageTag {
            $($(#[$doc])* $variant,)*
        }

        impl DamageTag {
            /// Every tag with its file name under `tags/damage_type`.
            pub(super) const ALL: &'static [(Self, &'static str)] = &[$((Self::$variant, $name),)*];
        }
    };
}

tags! {
    /// Armour does not reduce it.
    BypassesArmor => "bypasses_armor",
    /// It ignores invulnerability ticks.
    BypassesCooldown => "bypasses_cooldown",
    /// Resistance and enchantments do not reduce it.
    BypassesEffects => "bypasses_effects",
    /// Protection enchantments do not reduce it.
    BypassesEnchantments => "bypasses_enchantments",
    /// It hurts invulnerable entities.
    BypassesInvulnerability => "bypasses_invulnerability",
    /// Resistance does not reduce it.
    BypassesResistance => "bypasses_resistance",
    /// A shield does not block it.
    BypassesShield => "bypasses_shield",
    /// The armour of a tamed mob does not take it.
    BypassesBodyArmor => "bypasses_wolf_armor",
    /// Fire resistance prevents it.
    IsFire => "is_fire",
    /// Fall damage.
    IsFall => "is_fall",
    /// Running out of air.
    IsDrowning => "is_drowning",
    /// Explosion damage.
    IsExplosion => "is_explosion",
    /// Projectile damage.
    IsProjectile => "is_projectile",
    /// Some entity types take five times this.
    IsFreezing => "is_freezing",
    /// A helmet takes a quarter of it.
    DamagesHelmet => "damages_helmet",
    /// It does not knock back.
    NoKnockback => "no_knockback",
    /// A mob that takes it runs.
    PanicCauses => "panic_causes",
}

/// When the difficulty changes the damage to a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scaling {
    /// Never.
    Never,
    /// When a living entity that is not a player caused it.
    WhenCausedByLivingNonPlayer,
    /// Always.
    Always,
}

/// One damage type of the registry.
#[derive(Debug, Clone, PartialEq)]
pub struct DamageType {
    /// The ID, without the namespace where it is `minecraft`.
    pub name: String,
    /// What names it in the death messages.
    pub message_id: String,
    /// The food exhaustion a player gets from a hit.
    pub exhaustion: f32,
    /// When the difficulty scales it.
    pub scaling: Scaling,
    pub(super) tags: u32,
}

impl DamageType {
    /// The full ID, such as `minecraft:fall`.
    #[must_use]
    pub fn id(&self) -> String {
        if self.name.contains(':') {
            self.name.clone()
        } else {
            format!("minecraft:{}", self.name)
        }
    }

    /// Whether the type has the tag.
    #[must_use]
    pub fn has(&self, tag: DamageTag) -> bool {
        self.tags & (1 << tag as u32) != 0
    }
}

/// Who caused the damage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Cause {
    /// No entity: a fall, fire, starvation.
    #[default]
    Environment,
    /// A player.
    Player,
    /// A living entity that is not a player.
    Mob,
}

/// Everything a hit needs to know about where it comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Source {
    /// The damage type.
    pub kind: DamageKind,
    /// Who caused it.
    pub cause: Cause,
    /// Where it comes from: the direct entity or the explosion. For a
    /// projectile, a point behind the victim against its velocity.
    pub position: Option<[f64; 3]>,
    /// The type of the direct entity, without `minecraft:`, when it is not the attacker: an
    /// arrow or a lit TNT.
    pub direct: Option<&'static str>,
    /// The direct entity is the living attacker (a melee hit), so a shield
    /// reacts on the attacker.
    pub melee: bool,
    /// Added to the armour fraction by the weapon (breach is negative).
    pub armor_effectiveness: f32,
    /// How long the weapon disables a shield, in seconds (axes).
    pub disable_blocking_seconds: f32,
    /// A piercing arrow, which no shield blocks.
    pub piercing: bool,
    /// The weapon is in `#knocks_back_players_even_with_zero_damage`, such as a snowball.
    pub zero_knocks_back: bool,
    /// The arrow that hits, for the advancements of its kills.
    pub arrow: Option<ArrowShot>,
}

/// An arrow that a blow comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArrowShot {
    /// The number of its entity.
    pub entity: u64,
    /// Whether a crossbow shot it.
    pub crossbow: bool,
    /// Whether it flies on through what it hits.
    pub pierces: bool,
}

impl Source {
    /// A source without an entity: the environment.
    #[must_use]
    pub fn environment(kind: DamageKind) -> Self {
        Self {
            kind,
            cause: Cause::Environment,
            position: None,
            direct: None,
            melee: false,
            armor_effectiveness: 0.0,
            disable_blocking_seconds: 0.0,
            piercing: false,
            zero_knocks_back: false,
            arrow: None,
        }
    }

    /// A melee hit by a living attacker standing at `position`.
    #[must_use]
    pub fn melee(kind: DamageKind, cause: Cause, position: [f64; 3]) -> Self {
        Self {
            cause,
            position: Some(position),
            melee: true,
            ..Self::environment(kind)
        }
    }
}
