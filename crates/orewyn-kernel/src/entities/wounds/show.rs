//! The flames and the frost that the clients of a mob see.

use crate::kernel::entities::Entity;
use crate::model::MetadataValue;

/// The metadata index of the shared flags, the bit of the flames in it, and the index of the
/// ticks frozen.
const FLAGS: u8 = 0;
const ON_FIRE: i8 = 0x01;
const FROZEN: u8 = 7;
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
