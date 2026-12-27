//! The timers of a furnace or a brewing stand screen.

use crate::model::item::Timers;
use crate::protocol::generated::play::clientbound::ContainerSetData;
use crate::protocol::{VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// The four values of a furnace (the fuel left and its whole, the progress and its whole) or
/// of a brewing stand (the time left, the fuel left, and the whole of each).
pub(super) async fn send(io: &mut Io<marker::Play>, id: i32, t: Timers) -> Result<(), EdgeError> {
    let values = match t {
        Timers::Furnace(t) => [t.lit, t.lit_total, t.cooked, t.cook_total],
        Timers::Brewing(t) => [t.brew_time, t.fuel, t.total_brew_time, t.total_fuel],
    };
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
