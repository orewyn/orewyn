//! What the client gets of the chat of players.

use std::time::Instant;

use super::Relay;
use super::wire::{self, Signed};
use crate::model::{ChatLine, ChatSender, Message, Text};
use crate::net::auth::chat::{MAX_TRACKED, Signature};
use crate::protocol::generated::play::clientbound::{DisguisedChat, PlayerChat};
use crate::protocol::generated::types::FilterMask;
use crate::protocol::{VarInt, marker};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::control::Control;
use crate::edge::states::kick;

/// Shows the client a line of chat.
pub(crate) async fn deliver(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    control: &mut Control,
    line: ChatLine,
) -> Result<(), EdgeError> {
    if ctx.settings.chat.is_none() {
        return control.message_clicks.send(io, line.line).await;
    }
    if control.relay.muted {
        return Ok(());
    }
    match line.by {
        Some(sender) if verifiable(ctx, control, &sender) => {
            player_chat(io, ctx, control, *sender).await
        }
        _ => disguised(io, control, line.line).await,
    }
}

/// Whether the client can take the message as the sender's: it lists them, and
/// it has, or can be given, the session that signed it. A client that knows a
/// session takes an unsigned message of that player for a broken chain.
fn verifiable(ctx: &EdgeContext, control: &Control, sender: &ChatSender) -> bool {
    let session = ctx.roster.chat_session(sender.player).map(|s| s.session_id);
    let signed = sender.message.signed.as_ref().map(|s| s.session);
    control.others.lists(sender.player) && session == signed
}

async fn disguised(
    io: &mut Io<marker::Play>,
    control: &mut Control,
    mut line: Text,
) -> Result<(), EdgeError> {
    control.message_clicks.offer(&mut line, Instant::now());
    io.send(&DisguisedChat {
        message: crate::edge::states::world::component(&line)?,
        chat_type: wire::plain_type()?,
    })
    .await
}

async fn player_chat(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    control: &mut Control,
    sender: ChatSender,
) -> Result<(), EdgeError> {
    // The session goes first, or the client cannot verify the message.
    let session = sender.message.signed.as_ref().map(|s| s.session);
    if session.is_some() && control.others.session_of(sender.player) != session {
        control.others.tell_sessions(io, ctx).await?;
    }
    let chat_type = wire::bound_type(ctx, control, sender.form)?;
    let signed = sender
        .message
        .signed
        .as_deref()
        .map(Signed::of)
        .transpose()?;
    let global_index = VarInt(control.relay.sent);
    control.relay.sent = control.relay.sent.wrapping_add(1);
    let cache = &control.relay.cache;
    io.send(&PlayerChat {
        global_index,
        sender: sender.player,
        index: VarInt(sender.message.signed.as_ref().map_or(0, |s| s.index)),
        signature: signed.as_ref().map(Signed::signature),
        body: wire::body(cache, &sender.message.text, signed.as_ref())?,
        unsigned_content: None,
        filter_mask: FilterMask::PassThrough,
        chat_type,
    })
    .await?;
    match signed {
        Some(signed) => remember(io, &mut control.relay, &signed).await,
        None => Ok(()),
    }
}

/// Keeps what the client now holds of a signed message.
async fn remember(
    io: &mut Io<marker::Play>,
    relay: &mut Relay,
    signed: &Signed<'_>,
) -> Result<(), EdgeError> {
    let signature: &Signature = &signed.own;
    relay.cache.push(&signed.last_seen, signature);
    if relay.seen.add_pending(signature) > MAX_TRACKED {
        let reason = Message {
            translatable: Some("multiplayer.disconnect.too_many_pending_chats".to_owned()),
            ..Message::default()
        };
        return kick::disconnect(io, &reason).await;
    }
    Ok(())
}
