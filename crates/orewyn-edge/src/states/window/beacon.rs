//! The values of a beacon screen.

use crate::model::Effect;
use crate::model::item::BeaconData;
use crate::protocol::generated::play::clientbound::ContainerSetData;
use crate::protocol::{VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// The three values of a beacon: its layers, then each power as its effect ID plus one, or
/// 0 for none.
pub(super) async fn send(
    io: &mut Io<marker::Play>,
    id: i32,
    beacon: BeaconData,
) -> Result<(), EdgeError> {
    // The effects are declared in the order of their IDs.
    let power = |p: Option<Effect>| p.map_or(0, |p| p as i16 + 1);
    let values = [
        beacon.levels.into(),
        power(beacon.primary),
        power(beacon.secondary),
    ];
    for (property, value) in (0..).zip(values) {
        io.send(&ContainerSetData {
            container_id: VarInt(id),
            id: property,
            value,
        })
        .await?;
    }
    Ok(())
}
