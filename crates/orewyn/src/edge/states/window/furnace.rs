//! The timers of a furnace screen.

use crate::model::item::FurnaceTimes;
use crate::protocol::generated::play::clientbound::ContainerSetData;
use crate::protocol::{VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// The four values of a furnace: the fuel left and its whole, the progress and its whole.
pub(super) async fn send(
    io: &mut Io<marker::Play>,
    id: i32,
    t: FurnaceTimes,
) -> Result<(), EdgeError> {
    let values = [t.lit, t.lit_total, t.cooked, t.cook_total];
    for (property, value) in (0..).zip(values) {
        io.send(&ContainerSetData {
            container_id: VarInt(id),
            id: property,
            value: i16::try_from(value).unwrap_or(i16::MAX),
        })
        .await?;
    }
    Ok(())
}
