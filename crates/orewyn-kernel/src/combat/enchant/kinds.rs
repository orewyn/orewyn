//! Which enchantments the kernel reads, and their data files.

/// An enchantment that changes a combat number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enchant {
    /// Protection.
    Protection,
    /// Blast protection.
    BlastProtection,
    /// Fire protection.
    FireProtection,
    /// Feather falling.
    FeatherFalling,
    /// Projectile protection.
    ProjectileProtection,
    /// Sharpness.
    Sharpness,
    /// Smite.
    Smite,
    /// Bane of arthropods.
    BaneOfArthropods,
    /// Knockback.
    Knockback,
    /// Sweeping edge.
    SweepingEdge,
    /// Breach.
    Breach,
    /// Fire aspect.
    FireAspect,
    /// Thorns.
    Thorns,
    /// Efficiency.
    Efficiency,
    /// Aqua affinity.
    AquaAffinity,
    /// Unbreaking.
    Unbreaking,
    /// Mending.
    Mending,
    /// Curse of binding.
    BindingCurse,
    /// Curse of vanishing.
    VanishingCurse,
    /// Depth strider.
    DepthStrider,
    /// Frost walker.
    FrostWalker,
    /// Soul speed.
    SoulSpeed,
    /// Swift sneak.
    SwiftSneak,
    /// Respiration.
    Respiration,
    /// Power.
    Power,
    /// Punch.
    Punch,
    /// Flame.
    Flame,
    /// Infinity.
    Infinity,
    /// Multishot.
    Multishot,
    /// Piercing.
    Piercing,
    /// Quick charge.
    QuickCharge,
    /// Loyalty.
    Loyalty,
    /// Riptide.
    Riptide,
    /// Channeling.
    Channeling,
    /// Impaling.
    Impaling,
    /// Density.
    Density,
    /// Wind burst.
    WindBurst,
    /// Lunge.
    Lunge,
    /// Silk touch.
    SilkTouch,
    /// Lure.
    Lure,
    /// Luck of the sea.
    LuckOfTheSea,
    /// One that a data pack or a plugin adds, by its place among them.
    Added(u16),
}

impl Enchant {
    /// Where the values of this one are.
    pub(super) fn index(self) -> usize {
        match self {
            Self::Added(at) => COUNT + usize::from(at),
            kind => FILES
                .iter()
                .position(|(k, _)| *k == kind)
                .unwrap_or(usize::MAX),
        }
    }
}

/// One enchantment on an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Enchantment {
    /// Which one.
    pub kind: Enchant,
    /// The level, from 1.
    pub level: u8,
}

impl Enchantment {
    /// The one of vanilla's with the ID `id`, such as `minecraft:sharpness`, if the kernel
    /// reads it. [`EnchantmentValues::named`](super::EnchantmentValues::named) knows the
    /// added ones too.
    #[must_use]
    pub fn named(id: &str, level: i32) -> Option<Self> {
        let name = id.strip_prefix("minecraft:")?;
        let (kind, _) = FILES.iter().find(|(_, file)| *file == name)?;
        Self::of(*kind, level)
    }

    pub(super) fn of(kind: Enchant, level: i32) -> Option<Self> {
        let level = u8::try_from(level.clamp(0, 255)).ok().filter(|l| *l > 0)?;
        Some(Self { kind, level })
    }
}

pub(super) const COUNT: usize = 41;

pub(super) const FILES: [(Enchant, &str); COUNT] = [
    (Enchant::Protection, "protection"),
    (Enchant::BlastProtection, "blast_protection"),
    (Enchant::FireProtection, "fire_protection"),
    (Enchant::FeatherFalling, "feather_falling"),
    (Enchant::ProjectileProtection, "projectile_protection"),
    (Enchant::Sharpness, "sharpness"),
    (Enchant::Smite, "smite"),
    (Enchant::BaneOfArthropods, "bane_of_arthropods"),
    (Enchant::Knockback, "knockback"),
    (Enchant::SweepingEdge, "sweeping_edge"),
    (Enchant::Breach, "breach"),
    (Enchant::FireAspect, "fire_aspect"),
    (Enchant::Thorns, "thorns"),
    (Enchant::Efficiency, "efficiency"),
    (Enchant::AquaAffinity, "aqua_affinity"),
    (Enchant::Unbreaking, "unbreaking"),
    (Enchant::Mending, "mending"),
    (Enchant::BindingCurse, "binding_curse"),
    (Enchant::VanishingCurse, "vanishing_curse"),
    (Enchant::DepthStrider, "depth_strider"),
    (Enchant::FrostWalker, "frost_walker"),
    (Enchant::SoulSpeed, "soul_speed"),
    (Enchant::SwiftSneak, "swift_sneak"),
    (Enchant::Respiration, "respiration"),
    (Enchant::Power, "power"),
    (Enchant::Punch, "punch"),
    (Enchant::Flame, "flame"),
    (Enchant::Infinity, "infinity"),
    (Enchant::Multishot, "multishot"),
    (Enchant::Piercing, "piercing"),
    (Enchant::QuickCharge, "quick_charge"),
    (Enchant::Loyalty, "loyalty"),
    (Enchant::Riptide, "riptide"),
    (Enchant::Channeling, "channeling"),
    (Enchant::Impaling, "impaling"),
    (Enchant::Density, "density"),
    (Enchant::WindBurst, "wind_burst"),
    (Enchant::Lunge, "lunge"),
    (Enchant::SilkTouch, "silk_touch"),
    (Enchant::Lure, "lure"),
    (Enchant::LuckOfTheSea, "luck_of_the_sea"),
];
