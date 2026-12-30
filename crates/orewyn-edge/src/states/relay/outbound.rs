//! What the client gets of the chat of players.

use std::time::Instant;

use super::Relay;
use super::wire::{self, Signed};
use crate::model::{ChatLine, ChatSender, CommandMessage, Message, PlayerCommand, Text};
use crate::net::auth::chat::{MAX_TRACKED, Signature};
use crate::protocol::generated::play::clientbound::{DeleteChat, DisguisedChat, PlayerChat};
use crate::protocol::generated::types::{FilterMask, MessageSignature, PackedSignature};
use crate::protocol::{VarInt, marker};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::control::Control;
use crate::edge::states::kick;

/// Shows the client a system message or a line of chat, or takes a signed
/// message off its chat.
pub(crate) async fn deliver(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    control: &mut Control,
    command: PlayerCommand,
) -> Result<(), EdgeError> {
    match command {
        PlayerCommand::Message(text) => {
            let now = ctx.clock.now();
            control.message_clicks.send(io, text, now).await
        }
        PlayerCommand::Chat(line) => show(io, ctx, control, *line).await,
        PlayerCommand::DeleteChat(signature) if ctx.settings.chat.is_some() => {
            delete(io, &signature).await
        }
        _ => Ok(()),
    }
}

/// The signature goes in full, which every client can read: one that does
/// not show the message does nothing.
async fn delete(io: &mut Io<marker::Play>, signature: &[u8]) -> Result<(), EdgeError> {
    let bytes = Signature::try_from(signature)
        .map_err(|e| EdgeError::Setup(format!("a chat signature of the wrong length: {e}")))?;
    io.send(&DeleteChat {
        signature: PackedSignature::Full {
            signature: MessageSignature { bytes },
        },
    })
    .await
}

async fn show(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    control: &mut Control,
    line: ChatLine,
) -> Result<(), EdgeError> {
    if ctx.settings.chat.is_none() {
        return control
            .message_clicks
            .send(io, line.line, ctx.clock.now())
            .await;
    }
    if control.relay.muted {
        return Ok(());
    }
    match (line.by, line.command) {
        (Some(sender), command) if verifiable(ctx, control, &sender) => {
            player_chat(io, ctx, control, *sender, command.as_deref()).await
        }
        (_, Some(command)) => {
            io.send(&DisguisedChat {
                message: crate::edge::states::world::component(&Text::plain(
                    command.content.clone(),
                ))?,
                chat_type: wire::command_type(ctx, &command)?,
            })
            .await
        }
        (_, None) => disguised(io, control, line.line, ctx.clock.now()).await,
    }
}

/// Whether the client can take the message as the sender's: it lists them, and
/// it has, or can be given, the session that signed it. A client that knows a
/// session takes an unsigned message of that player for a broken chain.
fn verifiable(ctx: &EdgeContext, control: &Control, sender: &ChatSender) -> bool {
    let session = ctx.roster.chat_session(sender.player).map(|s| s.session_id);
    let signed = sender.message.signed.as_ref().map(|s| s.session);
    // A client breaks the chain of a sender whose messages arrive out of
    // order, which one that a plugin sends on late would.
    let in_order = sender.message.signed.as_ref().is_none_or(|s| {
        let last = control.relay.shown.get(&sender.player);
        last.is_none_or(|&(session, index)| session != s.session || index <= s.index)
    });
    control.others.lists(sender.player) && session == signed && in_order
}

async fn disguised(
    io: &mut Io<marker::Play>,
    control: &mut Control,
    mut line: Text,
    now: Instant,
) -> Result<(), EdgeError> {
    control.message_clicks.offer(&mut line, now);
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
    command: Option<&CommandMessage>,
) -> Result<(), EdgeError> {
    // The session goes first, or the client cannot verify the message.
    let session = sender.message.signed.as_ref().map(|s| s.session);
    if session.is_some() && control.others.session_of(sender.player) != session {
        control.others.tell_sessions(io, ctx).await?;
    }
    let chat_type = match command {
        Some(command) => wire::command_type(ctx, command)?,
        None => wire::bound_type(ctx, control, sender.form)?,
    };
    if let Some(s) = sender.message.signed.as_ref() {
        control
            .relay
            .shown
            .insert(sender.player, (s.session, s.index));
    }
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
        body: wire::body(cache, &sender.message.text, signed.as_ref(), &*ctx.clock)?,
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
