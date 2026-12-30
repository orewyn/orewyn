//! The world border, as a client is told it.

use crate::protocol::generated::play::clientbound::InitializeBorder;
use crate::protocol::{VarInt, VarLong, marker};
use orewyn_shared::world::border::{Border, MAX_CENTER};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// The whole border. Vanilla also has a packet for each field; this one sets them all.
pub(crate) async fn send(io: &mut Io<marker::Play>, border: &Border) -> Result<(), EdgeError> {
    let center = border.center();
    let (new_center_x, new_center_z) = (center.x, center.z);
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
