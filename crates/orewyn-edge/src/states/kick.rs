//! The end of a connection that the instance asks for.

use crate::model::{Message, Text};
use crate::protocol::generated::play::clientbound::Disconnect;
use crate::protocol::marker;

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::{component, translatable};

/// Says why and ends the connection, which the caller sees as an error.
pub(crate) async fn kick(io: &mut Io<marker::Play>, reason: &Text) -> Result<(), EdgeError> {
    let _ = io
        .send(&Disconnect {
            reason: component(reason)?,
        })
        .await;
    io.shutdown().await;
    Err(EdgeError::Refused(format!("kicked: {}", reason.to_plain())))
}

/// Like [`kick`], with a reason that the client may translate.
pub(crate) async fn disconnect(
    io: &mut Io<marker::Play>,
    reason: &Message,
) -> Result<(), EdgeError> {
    let Some(key) = &reason.translatable else {
        let literal = reason.literal.clone().unwrap_or_default();
        return kick(io, &Text::plain(literal)).await;
    };
    let reason = translatable(reason)?;
    let _ = io.send(&Disconnect { reason }).await;
    io.shutdown().await;
    Err(EdgeError::Refused(format!("kicked: {key}")))
}
