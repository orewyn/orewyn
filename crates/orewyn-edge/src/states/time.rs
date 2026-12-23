//! The age and time of day, as a client is told them.

use orewyn_protocol::generated::play::clientbound::SetTime;
use orewyn_protocol::generated::types::{ClockState, ClockUpdate};
use orewyn_protocol::{PrefixedVec, VarInt, VarLong, marker};

use crate::error::EdgeError;
use crate::io::Io;

/// The age and time of day. Clock 0 of the registry is the overworld's,
/// which an orewyn world's own time drives.
pub(crate) async fn send(
    io: &mut Io<marker::Play>,
    game: u64,
    day: u64,
    rate: f32,
) -> Result<(), EdgeError> {
    let clock = ClockUpdate {
        clock: VarInt(0),
        state: ClockState {
            total_ticks: VarLong(i64::try_from(day).unwrap_or(i64::MAX)),
            partial_tick: 0.0,
            rate,
        },
    };
    io.send(&SetTime {
        game_time: i64::try_from(game).unwrap_or(i64::MAX),
        clocks: PrefixedVec::new(vec![clock]).map_err(|e| EdgeError::Setup(e.to_string()))?,
    })
    .await
}
