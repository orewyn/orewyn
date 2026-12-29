//! The keys whose names have an enum of their own on the wire.

use super::{Form, Out, Row};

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
