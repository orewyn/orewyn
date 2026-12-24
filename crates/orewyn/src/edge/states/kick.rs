//! The end of a connection that the instance asks for.

use crate::model::{Message, Text};
use crate::protocol::generated::play::clientbound::Disconnect;
use crate::protocol::{Nbt, NbtCompound, NbtList, TextComponent, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::component;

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
    let literal = || Text::plain(reason.literal.clone().unwrap_or_default());
    let Some(key) = &reason.translatable else {
        return kick(io, &literal()).await;
    };
    let mut nbt = NbtCompound::default().with("translate", Nbt::String(key.clone()));
    if !reason.translatable_params.is_empty() {
        let params = reason.translatable_params.iter().cloned();
        let with = NbtList::new(params.map(Nbt::String).collect())
            .map_err(|e| EdgeError::Setup(e.to_string()))?;
        nbt.insert("with", Nbt::List(with));
    }
    let reason =
        TextComponent::from_nbt(Nbt::Compound(nbt)).map_err(|e| EdgeError::Setup(e.to_string()))?;
    let _ = io.send(&Disconnect { reason }).await;
    io.shutdown().await;
    Err(EdgeError::Refused(format!("kicked: {key}")))
}
