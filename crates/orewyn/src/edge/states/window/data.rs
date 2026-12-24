//! The numbers that a screen shows beside its slots.

use crate::model::item::{Stonecutter, Window};
use crate::protocol::generated::play::clientbound::ContainerSetData;
use crate::protocol::{VarInt, marker};

use super::{beacon, crafter, enchanting, timers};
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// Sends what `window` shows as numbers.
pub(super) async fn send(io: &mut Io<marker::Play>, window: &Window) -> Result<(), EdgeError> {
    if let Some(times) = window.timers {
        timers::send(io, window.id, times).await?;
    }
    if let Some(Stonecutter { selected, .. }) = &window.stonecutter {
        let value = selected.and_then(|s| i16::try_from(s).ok());
        property(io, window.id, value.unwrap_or(-1)).await?;
    }
    if let Some(screen) = &window.crafter {
        crafter::send(io, window.id, screen).await?;
    }
    if let Some(beacon) = window.beacon {
        beacon::send(io, window.id, beacon).await?;
    }
    if let Some(screen) = window.enchanting {
        enchanting::send(io, window.id, screen).await?;
    }
    if let Some(page) = window.page {
        property(io, window.id, i16::try_from(page).unwrap_or(i16::MAX)).await?;
    }
    Ok(())
}

/// Sends the first number of a screen.
async fn property(io: &mut Io<marker::Play>, id: i32, value: i16) -> Result<(), EdgeError> {
    io.send(&ContainerSetData {
        container_id: VarInt(id),
        id: 0,
        value,
    })
    .await
}
