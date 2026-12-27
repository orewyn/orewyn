//! The names that the values of a look take, in the order of vanilla's numbers.

use crate::model::Pose;

/// The poses by name.
pub const POSES: &[(&str, Pose)] = &[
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
pub const DYES: &[&str] = &[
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

pub(crate) const CATS: &[&str] = &[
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
pub(crate) const WOLVES: &[&str] = &[
    "ashen", "black", "chestnut", "pale", "rusty", "snowy", "spotted", "striped", "woods",
];
pub(crate) const CLIMATES: &[&str] = &["cold", "temperate", "warm"];
pub(crate) const NAUTILUSES: &[&str] = &["temperate", "warm"];

/// The villager types in registry order.
pub(crate) const VILLAGER_TYPES: &[&str] = &[
    "desert", "jungle", "plains", "savanna", "snow", "swamp", "taiga",
];
/// The villager professions in registry order.
pub(crate) const PROFESSIONS: &[&str] = &[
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

pub(crate) const RABBITS: &[(&str, i32)] = &[
    ("brown", 0),
    ("white", 1),
    ("black", 2),
    ("white_splotched", 3),
    ("gold", 4),
    ("salt", 5),
    ("evil", 99),
];

/// The kinds that grow up, whose flag of a baby is at index 16.
pub const AGEABLE: &[&str] = &[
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

/// A pattern's number is its body (0 small, 1 large) and, above it, its place on that body.
pub const FISH: &[(&str, i32)] = &[
    ("kob", 0),
    ("sunstreak", 0x100),
    ("snooper", 0x200),
    ("dasher", 0x300),
    ("brinely", 0x400),
    ("spotty", 0x500),
    ("flopper", 1),
    ("stripey", 0x101),
    ("glitter", 0x201),
    ("blockfish", 0x301),
    ("betty", 0x401),
    ("clayfish", 0x501),
];
