//! The names that the values of a look take, in the order of vanilla's numbers.

use crate::model::Pose;

pub(super) const POSES: &[(&str, Pose)] = &[
    ("standing", Pose::Standing),
    ("fall_flying", Pose::FallFlying),
    ("sleeping", Pose::Sleeping),
    ("swimming", Pose::Swimming),
    ("spin_attack", Pose::SpinAttack),
    ("crouching", Pose::Crouching),
    ("long_jumping", Pose::LongJumping),
    ("dying", Pose::Dying),
    ("croaking", Pose::Croaking),
    ("using_tongue", Pose::UsingTongue),
    ("sitting", Pose::Sitting),
    ("roaring", Pose::Roaring),
    ("sniffing", Pose::Sniffing),
    ("emerging", Pose::Emerging),
    ("digging", Pose::Digging),
    ("sliding", Pose::Sliding),
    ("shooting", Pose::Shooting),
    ("inhaling", Pose::Inhaling),
];

/// The dye colours in the order of their numbers.
pub(super) const DYES: &[&str] = &[
    "white",
    "orange",
    "magenta",
    "light_blue",
    "yellow",
    "lime",
    "pink",
    "gray",
    "light_gray",
    "cyan",
    "purple",
    "blue",
    "brown",
    "green",
    "red",
    "black",
];

pub(super) const CATS: &[&str] = &[
    "all_black",
    "black",
    "british_shorthair",
    "calico",
    "jellie",
    "persian",
    "ragdoll",
    "red",
    "siamese",
    "tabby",
    "white",
];
pub(super) const WOLVES: &[&str] = &[
    "ashen", "black", "chestnut", "pale", "rusty", "snowy", "spotted", "striped", "woods",
];
pub(super) const CLIMATES: &[&str] = &["cold", "temperate", "warm"];
pub(super) const NAUTILUSES: &[&str] = &["temperate", "warm"];

/// The villager types in registry order.
pub(super) const VILLAGER_TYPES: &[&str] = &[
    "desert", "jungle", "plains", "savanna", "snow", "swamp", "taiga",
];
/// The villager professions in registry order.
pub(super) const PROFESSIONS: &[&str] = &[
    "none",
    "armorer",
    "butcher",
    "cartographer",
    "cleric",
    "farmer",
    "fisherman",
    "fletcher",
    "leatherworker",
    "librarian",
    "mason",
    "nitwit",
    "shepherd",
    "toolsmith",
    "weaponsmith",
];

pub(super) const RABBITS: &[(&str, i32)] = &[
    ("brown", 0),
    ("white", 1),
    ("black", 2),
    ("white_splotched", 3),
    ("gold", 4),
    ("salt", 5),
    ("evil", 99),
];

/// The kinds that grow up, whose flag of a baby is at index 16.
pub(super) const AGEABLE: &[&str] = &[
    "armadillo",
    "axolotl",
    "bee",
    "camel",
    "camel_husk",
    "cat",
    "chicken",
    "cow",
    "dolphin",
    "donkey",
    "fox",
    "frog",
    "glow_squid",
    "goat",
    "happy_ghast",
    "hoglin",
    "horse",
    "llama",
    "mooshroom",
    "mule",
    "nautilus",
    "ocelot",
    "panda",
    "parrot",
    "pig",
    "polar_bear",
    "rabbit",
    "sheep",
    "skeleton_horse",
    "sniffer",
    "squid",
    "strider",
    "trader_llama",
    "turtle",
    "villager",
    "wandering_trader",
    "wolf",
    "zombie_horse",
    "zombie_nautilus",
    // Zombies, which have the flag at the same index.
    "zombie",
    "husk",
    "drowned",
    "frostbite",
    "zombie_villager",
    "zombified_piglin",
    "zoglin",
];
