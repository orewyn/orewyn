//! What the client does with the chat that arrives: it verifies it as the
//! vanilla client does, and fails where that one would complain.

use aws_lc_rs::signature::{RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey};

use crate::net::auth::chat::{Body, Link, Signature, signed_data};
use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::clientbound::{PlayerChat, PlayerInfoUpdate};
use crate::protocol::generated::play::serverbound::ChatAck;
use crate::protocol::generated::types::PackedSignature;
use crate::protocol::{IdOr, VarInt};
use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::{ClientError, unexpected};
use crate::tools::testclient::markup::markup;
use crate::tools::testclient::signed::{ChatKind, ChatReceived, ChatState, Session, render};

/// How many messages the client sees before it acknowledges them on its own.
const ACKNOWLEDGE_AFTER: i32 = 64;

impl TestClient {
    /// Keeps the client's chat state up to date with a play packet.
    pub(crate) async fn follow_chat(&mut self, packet: &Clientbound) -> Result<(), ClientError> {
        match packet {
            Clientbound::Login(_) => {
                self.chat.restart();
                self.announce_session().await?;
            }
            Clientbound::PlayerInfoUpdate(u) => self.chat.learn(u),
            Clientbound::PlayerInfoRemove(r) => {
                for id in r.profile_ids.iter() {
                    self.chat.sessions.remove(id);
                }
            }
            Clientbound::SystemChat(m) if !m.overlay => {
                let line = markup(&m.content);
                self.chat.note(ChatKind::System, line, None);
            }
            Clientbound::DisguisedChat(m) => {
                let line = render::disguised(m);
                self.chat.note(ChatKind::Disguised, line, None);
            }
            Clientbound::PlayerChat(m) => {
                if let Some(signature) = self.chat.verify(m)?
                    && self.chat.tracker.add(&signature) > ACKNOWLEDGE_AFTER
                    && !self.chat.silent
                {
                    let offset = VarInt(self.chat.tracker.take_offset());
                    // The instance may have closed; its reason is still to be read.
                    let _ = self.send_packet(&ChatAck { offset }).await;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl ChatState {
    /// A new join: everything but the key starts over.
    fn restart(&mut self) {
        *self = Self {
            key: self.key.take(),
            chat_type: self.chat_type,
            received: std::mem::take(&mut self.received),
            silent: self.silent,
            salt: self.salt,
            ..Self::default()
        };
    }

    fn note(&mut self, kind: ChatKind, line: String, sender: Option<uuid::Uuid>) {
        self.received.push(ChatReceived { kind, line, sender });
    }

    fn learn(&mut self, update: &PlayerInfoUpdate) {
        for entry in update.entries.items() {
            let Some(Some(data)) = &entry.chat_session else {
                continue;
            };
            let session = Session {
                id: data.session_id,
                key: data.public_key.key.to_vec(),
                last: None,
            };
            let old = self.sessions.get(&entry.profile_id);
            if old.is_none_or(|old| old.id != session.id) {
                self.sessions.insert(entry.profile_id, session);
            }
        }
    }

    /// The signature of a signed message, once it is verified.
    fn verify(&mut self, m: &PlayerChat) -> Result<Option<Signature>, ClientError> {
        let index = m.global_index.0;
        if index != self.expected {
            let expected = self.expected;
            return Err(unexpected(format!("global_index {index}, not {expected}")));
        }
        self.expected += 1;
        if let IdOr::Id(id) = m.chat_type.chat_type
            && usize::try_from(id).ok() != self.chat_type
        {
            return Err(unexpected(format!("chat type {id} is not minecraft:chat")));
        }
        let last_seen = self.unpack(&m.body.last_seen)?;
        let shown = render::player(m);
        let Some(signature) = &m.signature else {
            if self.sessions.contains_key(&m.sender) {
                return Err(unexpected("an unsigned message of a player with a session"));
            }
            self.note(ChatKind::Unsigned, shown, Some(m.sender));
            return Ok(None);
        };
        let session = self
            .sessions
            .get_mut(&m.sender)
            .ok_or_else(|| unexpected("a signed message of a player without a session"))?;
        let link = Link {
            sender: m.sender,
            session: session.id,
            index: m.index.0,
        };
        let body = Body {
            timestamp: m.body.timestamp,
            salt: m.body.salt,
            content: m.body.content.as_str(),
            last_seen: &last_seen,
        };
        UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, &session.key)
            .verify(&signed_data(&link, &body), &signature.bytes)
            .map_err(|_| unexpected(format!("bad signature on {shown:?}")))?;
        if session.last.is_some_and(|last| m.index.0 <= last) {
            return Err(unexpected(format!("index {} came again", m.index.0)));
        }
        session.last = Some(m.index.0);
        self.cache.push(&last_seen, &signature.bytes);
        self.note(ChatKind::Signed, shown, Some(m.sender));
        Ok(Some(signature.bytes))
    }

    /// The signatures of a body, with those named by their slot.
    fn unpack(&self, packed: &[PackedSignature]) -> Result<Vec<Signature>, ClientError> {
        packed
            .iter()
            .map(|packed| match packed {
                PackedSignature::Full { signature } => Ok(signature.bytes),
                PackedSignature::Cached { index_plus_one } => {
                    let slot = usize::try_from(index_plus_one.0 - 1).map_err(unexpected)?;
                    let known = self.cache.unpack(slot).copied();
                    known.ok_or_else(|| unexpected(format!("unknown cached signature {slot}")))
                }
            })
            .collect()
    }
}
