//! Which of vanilla's dispense behaviours an item has, of those that are built. Every other
//! item is thrown out.

/// A behaviour of `data/minecraft/dispense_behavior`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Behaviour {
    ArmorStand,
    BoneMeal,
    DefaultProjectile,
    EmptyBucket,
    FilledBucket,
    FireworkRocket,
    FlintAndSteel,
    GlassBottle,
    Glowstone,
    Honeycomb,
    Potion,
    Shears,
    ShulkerBox,
    SpawnEgg,
    ThrownPotion,
    Tnt,
    WindCharge,
}

impl Behaviour {
    /// Whether it shoots a projectile, whose sound takes the place of the click.
    pub(super) const fn shoots(self) -> bool {
        matches!(
            self,
            Self::DefaultProjectile | Self::FireworkRocket | Self::ThrownPotion | Self::WindCharge
        )
    }

    /// Whether the item is thrown out where it cannot act: vanilla's list of the behaviour
    /// ends in `drop_item`.
    pub(super) const fn throws(self) -> bool {
        matches!(
            self,
            Self::EmptyBucket
                | Self::FilledBucket
                | Self::GlassBottle
                | Self::Glowstone
                | Self::Honeycomb
                | Self::Potion
        )
    }
}

/// The behaviour of an item, by its name.
pub(super) fn of(item: &str) -> Option<Behaviour> {
    Some(match item.strip_prefix("minecraft:")? {
        "armor_stand" => Behaviour::ArmorStand,
        "bone_meal" => Behaviour::BoneMeal,
        "arrow" | "tipped_arrow" | "spectral_arrow" | "snowball" | "ice_ball" | "egg"
        | "blue_egg" | "brown_egg" => Behaviour::DefaultProjectile,
        // ponytail: a bottle o' enchanting is thrown out until it can fly (#680).
        "splash_potion" | "lingering_potion" => Behaviour::ThrownPotion,
        "wind_charge" => Behaviour::WindCharge,
        "firework_rocket" => Behaviour::FireworkRocket,
        "bucket" => Behaviour::EmptyBucket,
        // ponytail: fish buckets are thrown out until they are built (#680).
        "water_bucket" | "lava_bucket" | "powder_snow_bucket" => Behaviour::FilledBucket,
        "flint_and_steel" => Behaviour::FlintAndSteel,
        "glass_bottle" => Behaviour::GlassBottle,
        "glowstone" => Behaviour::Glowstone,
        "honeycomb" => Behaviour::Honeycomb,
        "potion" => Behaviour::Potion,
        // ponytail: shears cut a full hive only. Upgrade path: shearing of mobs (#680).
        "shears" => Behaviour::Shears,
        "tnt" => Behaviour::Tnt,
        name if name.ends_with("shulker_box") => Behaviour::ShulkerBox,
        name if name.ends_with("_spawn_egg") => Behaviour::SpawnEgg,
        _ => return None,
    })
}
