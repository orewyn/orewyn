//! The keys of how a monster fights and celebrates.

use super::{Form, Row, boolean, byte};

/// The spells in the order of vanilla's numbers.
const SPELLS: &[&str] = &[
    "none",
    "summon_vex",
    "fangs",
    "wololo",
    "disappear",
    "blindness",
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
        _ => return None,
    })
}
