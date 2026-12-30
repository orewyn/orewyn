//! What the client sends about signed chat.

use std::time::{SystemTime, UNIX_EPOCH};

use super::Relay;
use crate::model::{ChatMessage, ClientInfo, SignedChat};
use crate::net::auth::chat::{Body, Chain, ChatSession, Signature, session_key_is_signed};
use crate::net::auth::session::Profile;
use crate::protocol::Uuid;
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::play::serverbound::Chat;
use crate::protocol::generated::types::{ChatSessionData, LastSeenUpdate};

use crate::edge::context::EdgeContext;

mod command;

/// What a packet means for the connection.
pub(crate) enum Read {
    /// Disconnect with this translation key.
    Kick(&'static str),
    /// The signatures that the client says it last saw.
    Seen(Vec<Signature>),
}

const CHAT_FAILED: &str = "multiplayer.disconnect.chat_validation_failed";

impl Relay {
    /// Takes what a packet says about the chat session and about the messages
    /// that the client saw, before anything else reads the packet.
    pub(crate) fn read(&mut self, ctx: &EdgeContext, player: Uuid, packet: &Serverbound) -> Read {
        if ctx.settings.chat.is_none() {
            return Read::Seen(Vec::new());
        }
        let read = match packet {
            Serverbound::Chat(c) => self.acknowledge(&c.last_seen),
            Serverbound::ChatCommandSigned(c) => self.acknowledge(&c.last_seen),
            Serverbound::ChatAck(a) => match self.seen.apply_offset(a.offset.0) {
                Ok(()) => Some(Vec::new()),
                Err(_) => None,
            },
            Serverbound::ChatSessionUpdate(u) => {
                return match self.new_session(ctx, player, &u.session) {
                    Ok(()) => Read::Seen(Vec::new()),
                    Err(key) => Read::Kick(key),
                };
            }
            _ => Some(Vec::new()),
        };
        read.map_or(Read::Kick(CHAT_FAILED), Read::Seen)
    }

    fn acknowledge(&mut self, update: &LastSeenUpdate) -> Option<Vec<Signature>> {
        let (offset, bits) = (update.offset.0, update.acknowledged.0);
        self.seen.apply_update(offset, bits, update.checksum).ok()
    }

    /// Accepts the chat session of the player, if Mojang signed its key.
    fn new_session(
        &mut self,
        ctx: &EdgeContext,
        player: Uuid,
        data: &ChatSessionData,
    ) -> Result<(), &'static str> {
        let new = &data.public_key;
        let Some(services) = ctx.session_keys() else {
            return Ok(());
        };
        if self.key.as_ref() == Some(new) {
            return Ok(());
        }
        if self
            .key
            .as_ref()
            .is_some_and(|old| new.expires_at < old.expires_at)
        {
            return Err("multiplayer.disconnect.expired_public_key");
        }
        if services.is_empty() {
            tracing::debug!("a chat session is ignored: Mojang's public keys are not read");
            return Ok(());
        }
        let (der, signature): (&[u8], &[u8]) = (&new.key, &new.key_signature);
        if !session_key_is_signed(&services, player, new.expires_at, der, signature) {
            return Err("multiplayer.disconnect.invalid_public_key_signature");
        }
        let session = ChatSession {
            id: data.session_id,
            expires_at: new.expires_at,
            key: der.to_vec(),
        };
        self.chain = Some(Chain::new(player, session));
        self.key = Some(new.clone());
        ctx.roster.set_chat_session(player, data.clone());
        Ok(())
    }

    /// The message that the kernel gets for a chat packet, or the translation
    /// key that tells the player why there is none.
    pub(crate) fn say(
        &mut self,
        ctx: &EdgeContext,
        (profile, info): (&Profile, &ClientInfo),
        chat: &Chat,
        last_seen: &[Signature],
    ) -> Result<ChatMessage, &'static str> {
        if ctx.settings.chat.is_some() && info.chat_mode == "hidden" {
            return Err("chat.disabled.options");
        }
        let text = chat.message.as_str();
        let signed = match &mut self.chain {
            Some(chain) if ctx.settings.chat.is_some() => {
                let message = Signing {
                    text,
                    timestamp: chat.timestamp,
                    salt: chat.salt,
                    signature: chat.signature.as_ref().map(|s| &s.bytes),
                };
                let now = ctx.clock.wall();
                Some(Box::new(sign(chain, &message, last_seen, now)?))
            }
            _ if ctx.enforces_secure_chat() => return Err("chat.disabled.missingProfileKey"),
            _ => None,
        };
        tracing::trace!(user.name = %profile.name, "a chat message was taken");
        Ok(message(text, signed))
    }
}

/// A message with an ID of its own.
fn message(text: &str, signed: Option<Box<SignedChat>>) -> ChatMessage {
    let id = getrandom::u64().unwrap_or_default();
    ChatMessage {
        text: text.to_owned(),
        id: Uuid::from_u64_pair(id, getrandom::u64().unwrap_or_default()),
        signed,
    }
}

/// What a signature covers, but for the messages last seen.
struct Signing<'a> {
    text: &'a str,
    timestamp: i64,
    salt: i64,
    signature: Option<&'a Signature>,
}

/// Checks the signature of a message against the chain of its player.
fn sign(
    chain: &mut Chain,
    message: &Signing<'_>,
    last_seen: &[Signature],
    wall: SystemTime,
) -> Result<SignedChat, &'static str> {
    let now = wall.duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    let body = Body {
        timestamp: message.timestamp,
        salt: message.salt,
        content: message.text,
        last_seen,
    };
    let signature = message.signature;
    let index = chain
        .unpack(now, signature, &body)
        .map_err(crate::net::auth::chat::ChatError::translation_key)?;
    Ok(SignedChat {
        session: chain.session().id,
        index,
        timestamp: message.timestamp,
        salt: message.salt,
        signature: signature.map(|s| s.to_vec()).unwrap_or_default(),
        last_seen: last_seen.iter().map(|s| s.to_vec()).collect(),
    })
}
