//! The world border, as a client is told it.

use orewyn_protocol::generated::play::clientbound::InitializeBorder;
use orewyn_protocol::{VarInt, VarLong, marker};
use orewyn_world::border::{Border, MAX_CENTER};

use crate::error::EdgeError;
use crate::io::Io;

/// The whole border. Vanilla also has a packet for each field; this one sets them all.
pub(crate) async fn send(io: &mut Io<marker::Play>, border: &Border) -> Result<(), EdgeError> {
    let (new_center_x, new_center_z) = border.center();
    #[allow(clippy::cast_possible_truncation, reason = "a whole number that fits")]
    let max = MAX_CENTER as i32;
    io.send(&InitializeBorder {
        new_center_x,
        new_center_z,
        old_size: border.size(),
        new_size: border.lerp_target(),
        lerp_time: VarLong(border.lerp_time()),
        new_absolute_max_size: VarInt(max),
        warning_blocks: VarInt(border.warning_blocks),
        warning_time: VarInt(border.warning_time),
    })
    .await
}
