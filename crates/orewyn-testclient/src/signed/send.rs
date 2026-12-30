//! What the client sends: its chat session and its messages.

use orewyn_model::clock::{Clock as _, SystemClock};
use std::time::UNIX_EPOCH;

use crate::net::auth::chat::{Body, Link, Signature, checksum, signed_data};
use crate::protocol::generated::play::serverbound::{Chat, ChatCommandSigned, ChatSessionUpdate};
use crate::protocol::generated::types::{
    ArgumentSignature, ChatSessionData, LastSeenUpdate, MessageSignature, ProfilePublicKey,
};
use crate::protocol::{BoundedString, FixedBitSet, PrefixedBytes, PrefixedVec, Uuid, VarInt};
use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::{ClientError, unexpected};
use crate::tools::testclient::signed::PlayerKey;

/// How a message is made wrong on purpose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tamper {
    /// As vanilla sends it.
    No,
    /// One byte of the signature is flipped.
    Signature,
    /// The message is signed with this time, in milliseconds since 1970.
    Timestamp(i64),
    /// The first place of the window is acknowledged, whatever it holds.
    Acknowledgement,
}

fn now() -> i64 {
    let since = SystemClock.wall().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

impl TestClient {
    /// Signs from now on with `key`: announces a chat session for it, now if
    /// the client is in play, and again after each join.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn chat_session(&mut self, key: PlayerKey) -> Result<(), ClientError> {
        self.chat.key = Some(key);
        if self.state == crate::protocol::State::Play {
            self.announce_session().await?;
        }
        Ok(())
    }

    /// Whether the instance has taken the chat session that this client
    /// announced last: it tells the client its own session then. One that is
    /// announced before the instance has read the services' keys is ignored.
    #[must_use]
    pub fn chat_session_taken(&self) -> bool {
        let told = self.profile_id.and_then(|id| self.chat.sessions.get(&id));
        let announced = self.chat.own.map(|(id, _)| id);
        announced.is_some() && told.map(|session| session.id) == announced
    }

    /// Stops sending `chat_ack`, as no vanilla client does.
    pub const fn never_acknowledge(&mut self) {
        self.chat.silent = true;
    }

    /// Takes the lines of chat that arrived since the last call.
    pub fn take_chat(&mut self) -> Vec<crate::tools::testclient::signed::ChatReceived> {
        std::mem::take(&mut self.chat.received)
    }

    pub(super) async fn announce_session(&mut self) -> Result<(), ClientError> {
        let Some(key) = &self.chat.key else {
            return Ok(());
        };
        // A new ID for each session, apart from those of other clients.
        let mine = self.profile_id.unwrap_or_default().as_u128();
        let id = Uuid::from_u128(mine ^ u128::from(now().unsigned_abs()));
        let update = ChatSessionUpdate {
            session: ChatSessionData {
                session_id: id,
                public_key: ProfilePublicKey {
                    expires_at: key.expires_at,
                    key: PrefixedBytes::new(key.public.clone()).map_err(unexpected)?,
                    key_signature: PrefixedBytes::new(key.signature.clone()).map_err(unexpected)?,
                },
            },
        };
        self.chat.own = Some((id, 0));
        self.send_packet(&update).await
    }

    /// Sends a chat message: signed once the client has a chat session, else
    /// unsigned.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn say(&mut self, message: &str) -> Result<(), ClientError> {
        self.say_tampered(message, Tamper::No).await
    }

    /// [`TestClient::say`] with one thing wrong.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn say_tampered(&mut self, message: &str, tamper: Tamper) -> Result<(), ClientError> {
        let message = BoundedString::truncated(message);
        let (offset, mut bits, seen) = self.chat.tracker.update();
        if tamper == Tamper::Acknowledgement {
            bits[0] |= 1;
        }
        let timestamp = match tamper {
            Tamper::Timestamp(at) => at,
            _ => now(),
        };
        self.chat.salt += 1;
        let body = Body {
            timestamp,
            salt: self.chat.salt,
            content: message.as_str(),
            last_seen: &seen,
        };
        let mut signature = self.sign(&body)?;
        if let (Tamper::Signature, Some(bytes)) = (tamper, &mut signature) {
            bytes[0] ^= 1;
        }
        let packet = Chat {
            timestamp,
            salt: self.chat.salt,
            signature: signature.map(|bytes| MessageSignature { bytes }),
            last_seen: LastSeenUpdate {
                offset: VarInt(offset),
                acknowledged: FixedBitSet(bits),
                checksum: checksum(&seen),
            },
            message,
        };
        self.send_packet(&packet).await
    }

    /// Runs a command whose `name` argument, a `minecraft:message` of
    /// `text`, is signed as the vanilla client signs it: with a chat session,
    /// else without a signature.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn signed_command(
        &mut self,
        line: &str,
        (name, text): (&str, &str),
    ) -> Result<(), ClientError> {
        self.signed_command_tampered(line, (name, text), Tamper::No)
            .await
    }

    /// [`TestClient::signed_command`] with one thing wrong.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn signed_command_tampered(
        &mut self,
        line: &str,
        (name, text): (&str, &str),
        tamper: Tamper,
    ) -> Result<(), ClientError> {
        let (offset, bits, seen) = self.chat.tracker.update();
        let timestamp = now();
        self.chat.salt += 1;
        let body = Body {
            timestamp,
            salt: self.chat.salt,
            content: text,
            last_seen: &seen,
        };
        let mut signature = self.sign(&body)?;
        if let (Tamper::Signature, Some(bytes)) = (tamper, &mut signature) {
            bytes[0] ^= 1;
        }
        let signatures = signature.map(|bytes| ArgumentSignature {
            name: BoundedString::truncated(name),
            signature: MessageSignature { bytes },
        });
        let packet = ChatCommandSigned {
            command: BoundedString::truncated(line),
            timestamp,
            salt: self.chat.salt,
            argument_signatures: PrefixedVec::new(signatures.into_iter().collect())
                .map_err(unexpected)?,
            last_seen: LastSeenUpdate {
                offset: VarInt(offset),
                acknowledged: FixedBitSet(bits),
                checksum: checksum(&seen),
            },
        };
        self.send_packet(&packet).await
    }

    fn sign(&mut self, body: &Body<'_>) -> Result<Option<Signature>, ClientError> {
        let (Some(key), Some((session, index)), Some(sender)) =
            (&self.chat.key, &mut self.chat.own, self.profile_id)
        else {
            return Ok(None);
        };
        let link = Link {
            sender,
            session: *session,
            index: *index,
        };
        let signature = key.sign(&signed_data(&link, body))?;
        *index += 1;
        Ok(Some(signature))
    }
}
