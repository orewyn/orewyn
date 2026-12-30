//! The keys whose values have a type of their own on the wire, and those of an enderman.

use super::{Form, Out, Row, boolean};

const ARMADILLO: &[&str] = &["idle", "rolling", "scared", "unrolling"];
const COPPER_GOLEM: &[&str] = &[
    "idle",
    "getting_item",
    "getting_no_item",
    "dropping_item",
    "dropping_no_item",
];
const SNIFFER: &[&str] = &[
    "idling",
    "feeling_happy",
    "scenting",
    "sniffing",
    "searching",
    "digging",
    "rising",
];
/// The sides in the order of vanilla's numbers.
const FACES: &[&str] = &["down", "up", "north", "south", "west", "east"];
const WEATHER: &[&str] = &["unaffected", "exposed", "weathered", "oxidized"];

/// Where a state of a kind goes, and what it takes.
pub(super) fn row(kind: &str, key: &str) -> Option<Row> {
    let (index, names, out) = match (kind, key) {
        ("enderman", "carried_block") => {
            return Some(Row {
                index: 16,
                form: Form::Int(0, i32::MAX),
                out: Out::OptionalBlockState,
            });
        }
        ("enderman", "angry") => return Some(boolean(17)),
        ("armadillo", "state") => (18, ARMADILLO, Out::ArmadilloState),
        ("copper_golem", "weather_state") => (16, WEATHER, Out::WeatheringCopperState),
        ("copper_golem", "state") => (17, COPPER_GOLEM, Out::CopperGolemState),
        ("shulker", "attach_face") => (16, FACES, Out::Direction),
        ("sniffer", "state") => (18, SNIFFER, Out::SnifferState),
        _ => return None,
    };
    Some(Row {
        index,
        form: Form::Choice(names, 0),
        out,
    })
}
