//! The living entities that walk or swim as in vanilla 26.4.1, with their step height
//! attribute. Their sizes are in [`super::sizes`].
//!
//! `ponytail:` a table in the source, so a version change means updating
//! it; let `cargo xtask extract-data` write them as a report. Left out, and so held
//! where they are: the armour stand. Upgrade path: its movement.

use orewyn_shared::world::physics::Aloft;

use orewyn_shared::world::physics::Swim;

/// The walkers that fly when their drive says so. These and the fish heed, and the others
/// ignore,
/// [`Drive::flight`](orewyn_shared::world::physics::Drive::flight).
pub(super) const FLYERS: &[&str] = &["allay", "bat", "bee", "ender_dragon", "parrot", "wither"];

/// How a mob of this type goes through the air, as in 26.4.1.
pub(super) fn aloft(name: &str) -> Aloft {
    match name {
        // As `aiStep` of the dragon.
        "ender_dragon" => Aloft::Ghosts {
            speed: 0.06,
            drag: 0.91,
            drag_y: 0.91,
        },
        "ghast" => Aloft::Soars(0.02),
        // Five thirds of its flying speed attribute of 0.05.
        "happy_ghast" => Aloft::Soars(0.05 * 5.0 / 3.0),
        "phantom" => Aloft::Soars(0.2),
        // What its move control adds to its speed, and the drag of the air without gravity.
        "vex" => Aloft::Ghosts {
            speed: 0.05,
            drag: 0.91,
            drag_y: 0.98,
        },
        "wither" => Aloft::Damps,
        _ => Aloft::Plain,
    }
}

/// The flyers that stay where they are until a mind drives them: gravity would take them
/// out of the air.
pub(super) const HOVERERS: [&str; 3] = ["allay", "bat", "ender_dragon"];

/// The walkers that swim and walk on land and breathe in both, as the axolotl of 26.4.1: they
/// never flop and no current pushes them.
pub(super) const AMPHIBIANS: &[&str] = &["axolotl", "frog", "turtle", "zombie_nautilus"];

/// The walkers that swim and walk on land but suffocate there, as the nautilus of 26.4.1. They
/// never flop and no current pushes them.
pub(super) const WATER_WALKERS: &[&str] = &["nautilus"];

/// The walkers that swim, flop on land and never suffocate, as the guardians of 26.4.1. A
/// current pushes them.
pub(super) const GUARDIANS: &[&str] = &["elder_guardian", "guardian"];

/// The walkers that swim, as `AbstractFish` of 26.4.1: they flop and suffocate out of water.
const FISH: [&str; 5] = ["cod", "pufferfish", "salmon", "tadpole", "tropical_fish"];

/// How a mob of this type swims, if it swims at all. A wader swims only as its drive says.
pub(super) fn swim_of(name: &str) -> Option<Swim> {
    let of_speed = Swim {
        push: None,
        sinks: false,
        drifted: false,
    };
    let strong = |drifted| Swim {
        push: Some(0.1),
        sinks: true,
        drifted,
    };
    match name {
        "frog" | "nautilus" | "zombie_nautilus" => Some(of_speed),
        "turtle" => Some(strong(false)),
        _ if GUARDIANS.contains(&name) => Some(strong(true)),
        _ => [&FISH[..], AMPHIBIANS, DIVERS]
            .iter()
            .any(|s| s.contains(&name))
            .then_some(Swim::FISH),
    }
}

/// The walkers that lava holds up, as the strider of 26.4.1: fire and lava do not hurt them,
/// and water does.
pub(super) const LAVA_WALKERS: &[&str] = &["strider"];
/// The walkers that swim as a fish does but breathe air, as the dolphin of 26.4.1: they never
/// flop, no current pushes them and they hold their breath for long.
pub(super) const DIVERS: &[&str] = &["dolphin"];

/// The walkers that swim only while their drive holds them up
/// ([`Drive::flight`](orewyn_shared::world::physics::Drive::flight)), and else walk, also on the
/// floor of water, as the drowned of 26.4.1. They breathe in water.
pub(super) const WADERS: &[&str] = &["drowned"];

/// The walkers that climb the walls they run into, as `Spider` of 26.4.1.
pub(super) const CLIMBERS: &[&str] = &["cave_spider", "spider"];

/// Whether a mob of this type lives in water and out of it.
pub(super) fn breathes_anywhere(name: &str) -> bool {
    AMPHIBIANS.contains(&name) || WADERS.contains(&name)
}

/// The walkers that nothing moves, as the shulker of 26.4.1: no gravity, push or hit does.
/// They have a body so that a mind is asked for them.
pub(super) const ANCHORED: &[&str] = &["shulker"];

/// Name and step height.
pub(super) const WALKERS: &[(&str, f32)] = &[
    // Flies, as the bat.
    ("allay", 0.6),
    ("armadillo", 0.6),
    ("axolotl", 1.0),
    // Flies too. Until a mind drives it, it stays where it is.
    ("bat", 0.6),
    // Flies, by the vertical input of its drive.
    ("bee", 0.6),
    ("blaze", 0.6),
    ("bogged", 0.6),
    ("breeze", 0.6),
    ("camel", 1.5),
    ("camel_husk", 1.5),
    ("cat", 0.6),
    ("cave_spider", 0.6),
    ("chicken", 0.6),
    ("cod", 0.6),
    ("copper_golem", 1.0),
    ("cow", 0.6),
    ("creaking", 1.062_5),
    ("creeper", 0.6),
    ("dolphin", 0.6),
    ("donkey", 1.0),
    ("drowned", 0.6),
    ("elder_guardian", 0.6),
    // Flies through everything, and is hit in parts.
    ("ender_dragon", 0.6),
    ("enderman", 1.0),
    ("endermite", 0.6),
    ("evoker", 0.6),
    ("fox", 0.6),
    ("frog", 1.0),
    ("frostbite", 0.6),
    ("ghast", 0.6),
    ("giant", 0.6),
    ("glow_squid", 0.6),
    ("goat", 0.6),
    ("guardian", 0.6),
    ("happy_ghast", 0.6),
    ("hoglin", 0.6),
    ("horse", 1.0),
    ("husk", 0.6),
    ("illusioner", 0.6),
    ("iron_golem", 1.0),
    ("llama", 1.0),
    ("magma_cube", 0.6),
    // No mind drives it, so it only falls and is pushed.
    ("mannequin", 0.6),
    ("mooshroom", 0.6),
    ("mule", 1.0),
    ("nautilus", 0.6),
    ("ocelot", 0.6),
    ("panda", 0.6),
    ("parched", 0.6),
    // Flies as a bee does, and falls as slowly as a chicken when nothing drives it.
    ("parrot", 0.6),
    ("phantom", 0.6),
    ("pig", 0.6),
    ("piglin", 0.6),
    ("piglin_brute", 0.6),
    ("pillager", 0.6),
    ("polar_bear", 0.6),
    ("pufferfish", 0.6),
    ("rabbit", 0.6),
    ("ravager", 1.0),
    ("salmon", 0.6),
    ("sheep", 0.6),
    // Stays where its mind puts it.
    ("shulker", 0.6),
    ("silverfish", 0.6),
    ("skeleton", 0.6),
    ("skeleton_horse", 1.0),
    ("slime", 0.6),
    ("sniffer", 0.6),
    ("snow_golem", 0.6),
    ("spider", 0.6),
    ("squid", 0.6),
    ("stray", 0.6),
    ("strider", 0.6),
    ("sulfur_cube", 0.6),
    ("tadpole", 0.6),
    ("trader_llama", 1.0),
    ("tropical_fish", 0.6),
    ("turtle", 1.0),
    ("vex", 0.6),
    ("villager", 0.6),
    ("vindicator", 0.6),
    ("wandering_trader", 0.6),
    ("warden", 0.6),
    ("witch", 0.6),
    ("wither", 0.6),
    ("wither_skeleton", 0.6),
    ("wolf", 0.6),
    ("zoglin", 0.6),
    ("zombie", 0.6),
    ("zombie_horse", 1.0),
    ("zombie_nautilus", 0.6),
    ("zombie_villager", 0.6),
    ("zombified_piglin", 0.6),
];
