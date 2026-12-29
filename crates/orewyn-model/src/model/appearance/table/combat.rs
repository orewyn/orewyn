//! The keys of how a monster fights and celebrates.

use super::{Form, Row, boolean, byte, int};

/// The spells in the order of vanilla's numbers.
const SPELLS: &[&str] = &[
    "none",
    "summon_vex",
    "fangs",
    "wololo",
    "disappear",
    "blindness",
];

/// The phases of the ender dragon, in the order of vanilla's numbers.
const DRAGON_PHASES: &[&str] = &[
    "holding_pattern",
    "strafe_player",
    "landing_approach",
    "landing",
    "takeoff",
    "sitting_flaming",
    "sitting_scanning",
    "sitting_attacking",
    "charging_player",
    "dying",
    "hovering",
];

/// Where a combat pose of a kind goes, and what it takes.
pub(super) fn row(kind: &str, key: &str) -> Option<Row> {
    Some(match (kind, key) {
        // The flag of a mob that attacks. Its model says what it does with its arms.
        (
            "zombie" | "husk" | "drowned" | "frostbite" | "zombie_villager" | "zombified_piglin"
            | "skeleton" | "stray" | "bogged" | "wither_skeleton" | "parched" | "piglin"
            | "piglin_brute" | "pillager" | "vindicator" | "evoker" | "illusioner",
            "aggressive",
        ) => byte(15, Form::Flag(0x04)),
        (
            "pillager" | "vindicator" | "evoker" | "illusioner" | "witch" | "ravager",
            "celebrating",
        ) => boolean(16),
        ("pillager", "charging_crossbow") | ("witch", "drinking") => boolean(17),
        ("piglin", "charging_crossbow") => boolean(18),
        ("piglin", "dancing") => boolean(19),
        ("evoker" | "illusioner", "spell") => byte(17, Form::Choice(SPELLS, 0)),
        ("vex", "charging") => byte(16, Form::Flag(0x01)),
        // A client takes a dragon that it was told nothing of to hover.
        ("ender_dragon", "phase") => int(16, Form::Choice(DRAGON_PHASES, 0)),
        _ => return None,
    })
}
