//! What the clients of a mob are shown of its surroundings: flames, frost and swimming.

use crate::kernel::entities::Entity;
use crate::kernel::entities::walkers::WADERS;
use crate::model::{MetadataValue, Pose};

/// The metadata index of the shared flags, the bit of the flames in it, and the index of the
/// ticks frozen.
const FLAGS: u8 = 0;
const ON_FIRE: i8 = 0x01;
const FROZEN: u8 = 7;
/// The metadata index of the pose.
const POSE: u8 = 6;

/// Shows the flames and the frost of a mob where its clients see something else, as after a
/// load, which keeps what was shown but not the fire and the cold.
pub(super) fn show_exposure(e: &mut Entity) {
    let shown = |wanted: u8| {
        e.metadata
            .iter()
            .find(|(i, _)| *i == wanted)
            .map(|(_, v)| v)
    };
    let flags = match shown(FLAGS) {
        Some(MetadataValue::Byte(flags)) => *flags,
        _ => 0,
    };
    let frozen = match shown(FROZEN) {
        Some(MetadataValue::Int(ticks)) => *ticks,
        _ => 0,
    };
    let flames = if e.wounds.exposure.burning() {
        ON_FIRE
    } else {
        0
    };
    let wanted = (flags & !ON_FIRE) | flames;
    if wanted != flags {
        e.describe(vec![(FLAGS, MetadataValue::Byte(wanted))]);
    }
    let cold = e.wounds.exposure.frozen;
    if cold != frozen {
        e.describe(vec![(FROZEN, MetadataValue::Int(cold))]);
    }
}

/// Shows a drowned that swims under water in the pose of a swimmer.
pub(super) fn show_swimming(e: &mut Entity, under_water: bool) {
    if !e.kind.info().is_some_and(|k| WADERS.contains(&k.name)) {
        return;
    }
    let pose = if under_water && e.living.as_ref().is_some_and(|b| b.swim.is_some()) {
        Pose::Swimming
    } else {
        Pose::Standing
    };
    let shown = e.metadata.iter().find(|(i, _)| *i == POSE);
    let shown = shown.map_or(&MetadataValue::Pose(Pose::Standing), |(_, v)| v);
    if *shown != MetadataValue::Pose(pose) {
        e.describe(vec![(POSE, MetadataValue::Pose(pose))]);
    }
}
