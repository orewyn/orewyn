//! Which of vanilla's dispense behaviours an item has, of those that are built. Every other
//! item is thrown out.

use orewyn_shared::world::BoatKind;

/// A behaviour of `data/minecraft/dispense_behavior`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Behaviour {
    ArmorStand,
    Boat,
    BoneMeal,
    Brush,
    CarvedPumpkin,
    Chest,
    DefaultProjectile,
    EmptyBucket,
    Equipment,
    FilledBucket,
    FireCharge,
    FireworkRocket,
    FlintAndSteel,
    GlassBottle,
    Glowstone,
    Honeycomb,
    Minecart,
    Potion,
    Shears,
    ShulkerBox,
    SpawnEgg,
    ThrownPotion,
    Tnt,
    WindCharge,
    WitherSkeletonSkull,
}

impl Behaviour {
    /// Whether it shoots a projectile, whose sound takes the place of the click.
    pub(super) const fn shoots(self) -> bool {
        matches!(
            self,
            Self::DefaultProjectile
                | Self::FireCharge
                | Self::FireworkRocket
                | Self::ThrownPotion
                | Self::WindCharge
        )
    }

    /// Whether the item is thrown out where it cannot act: vanilla's list of the behaviour
    /// ends in `drop_item`.
    pub(super) const fn throws(self) -> bool {
        matches!(
            self,
            Self::Boat
                | Self::Chest
                | Self::EmptyBucket
                | Self::Equipment
                | Self::FilledBucket
                | Self::GlassBottle
                | Self::Glowstone
                | Self::Honeycomb
                | Self::Minecart
                | Self::Potion
        )
    }
}

/// The behaviour of an item, by its name.
pub(super) fn of(item: &str) -> Option<Behaviour> {
    Some(match item.strip_prefix("minecraft:")? {
        "armor_stand" => Behaviour::ArmorStand,
        "bone_meal" => Behaviour::BoneMeal,
        "chest" => Behaviour::Chest,
        _ if BoatKind::of(item).is_some() => Behaviour::Boat,
        "brush" => Behaviour::Brush,
        "arrow" | "tipped_arrow" | "spectral_arrow" | "snowball" | "ice_ball" | "egg"
        | "blue_egg" | "brown_egg" => Behaviour::DefaultProjectile,
        "splash_potion" | "lingering_potion" | "experience_bottle" => Behaviour::ThrownPotion,
        "wind_charge" => Behaviour::WindCharge,
        "fire_charge" => Behaviour::FireCharge,
        "firework_rocket" => Behaviour::FireworkRocket,
        "bucket" => Behaviour::EmptyBucket,
        "carved_pumpkin" => Behaviour::CarvedPumpkin,
        "wither_skeleton_skull" => Behaviour::WitherSkeletonSkull,
        "water_bucket"
        | "lava_bucket"
        | "powder_snow_bucket"
        | "cod_bucket"
        | "salmon_bucket"
        | "pufferfish_bucket"
        | "tropical_fish_bucket"
        | "axolotl_bucket"
        | "tadpole_bucket"
        | "sulfur_cube_bucket" => Behaviour::FilledBucket,
        "flint_and_steel" => Behaviour::FlintAndSteel,
        "glass_bottle" => Behaviour::GlassBottle,
        "glowstone" => Behaviour::Glowstone,
        "honeycomb" => Behaviour::Honeycomb,
        "potion" => Behaviour::Potion,
        "shears" => Behaviour::Shears,
        "tnt" => Behaviour::Tnt,
        // ponytail: a command block minecart is thrown out, and a cart takes no name or data
        // from its item. Upgrade paths: the command block cart with #1363, the name and data with #2105.
        name if name.ends_with("minecart") => Behaviour::Minecart,
        name if wearable(name) => Behaviour::Equipment,
        name if name.ends_with("shulker_box") => Behaviour::ShulkerBox,
        name if name.ends_with("_spawn_egg") => Behaviour::SpawnEgg,
        _ => return None,
    })
}

/// Whether vanilla's behaviour of the item, without `minecraft:`, is `equipment`.
fn wearable(item: &str) -> bool {
    const NAMED: [&str; 10] = [
        "creeper_head",
        "dragon_head",
        "elytra",
        "piglin_head",
        "player_head",
        "saddle",
        "shield",
        "skeleton_skull",
        "wolf_armor",
        "zombie_head",
    ];
    const ENDS: [&str; 7] = [
        "_boots",
        "_chestplate",
        "_harness",
        "_helmet",
        "_horse_armor",
        "_leggings",
        "_nautilus_armor",
    ];
    // The carpets of the colours, which llamas wear, and not those of moss.
    NAMED.contains(&item)
        || ENDS.iter().any(|end| item.ends_with(end))
        || item.ends_with("_carpet") && !item.ends_with("moss_carpet")
}
