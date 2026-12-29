//! The chain of the messages of one chat session, as the server follows it.

use uuid::Uuid;

use super::{Body, ChatSession, Link, Signature};

/// Why a message is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ChatError {
    /// The message has no signature.
    #[error("the message is not signed")]
    MissingSignature,
    /// The key of the session is no longer valid.
    #[error("the chat key has expired")]
    ExpiredKey,
    /// An earlier message broke the chain.
    #[error("the message chain is broken")]
    ChainBroken,
    /// The message is older than the one before it.
    #[error("the message is out of order")]
    OutOfOrder,
    /// The signature does not fit the message.
    #[error("the signature is not valid")]
    InvalidSignature,
}

impl ChatError {
    /// The translation key of the message for the player.
    #[must_use]
    pub fn translation_key(self) -> &'static str {
        match self {
            Self::MissingSignature => "chat.disabled.missingProfileKey",
            Self::ExpiredKey => "chat.disabled.expiredProfileKey",
            Self::ChainBroken => "chat.disabled.chain_broken",
            Self::OutOfOrder => "chat.disabled.out_of_order_chat",
            Self::InvalidSignature => "chat.disabled.invalid_signature",
        }
    }
}

/// One for each chat session that a connection had accepted.
#[derive(Debug, Clone)]
pub struct Chain {
    sender: Uuid,
    session: ChatSession,
    next: i32,
    last_timestamp: i64,
    broken: bool,
}

impl Chain {
    /// The start of the chain of `sender` in `session`.
    #[must_use]
    pub fn new(sender: Uuid, session: ChatSession) -> Self {
        Self {
            sender,
            session,
            next: 0,
            last_timestamp: 0,
            broken: false,
        }
    }

    /// The session of the chain.
    #[must_use]
    pub fn session(&self) -> &ChatSession {
        &self.session
    }

    /// Refuses every later message of this chain.
    pub fn break_chain(&mut self) {
        self.broken = true;
    }

    /// Passes over `count` links that the client signed and nobody checks:
    /// the message arguments of a command.
    // ponytail: orewyn/orewyn#2623 checks and relays these signatures.
    pub fn skip(&mut self, count: usize) {
        let next = i32::try_from(count)
            .ok()
            .and_then(|n| self.next.checked_add(n));
        match next {
            Some(next) => self.next = next,
            None => self.break_chain(),
        }
    }

    /// Checks the next message, at the time `now` in milliseconds, and gives
    /// its index in the chain.
    ///
    /// # Errors
    ///
    /// Fails if the message must not be taken. A message out of order or with
    /// a bad signature also breaks the chain.
    pub fn unpack(
        &mut self,
        now: i64,
        signature: Option<&Signature>,
        body: &Body<'_>,
    ) -> Result<i32, ChatError> {
        let signature = signature.ok_or(ChatError::MissingSignature)?;
        if self.session.expires_at < now {
            return Err(ChatError::ExpiredKey);
        }
        if self.broken {
            return Err(ChatError::ChainBroken);
        }
        if body.timestamp < self.last_timestamp {
            self.break_chain();
            return Err(ChatError::OutOfOrder);
        }
        self.last_timestamp = body.timestamp;
        let link = Link {
            sender: self.sender,
            session: self.session.id,
            index: self.next,
        };
        if !self.session.signed(&link, body, signature) {
            self.break_chain();
            return Err(ChatError::InvalidSignature);
        }
        match self.next.checked_add(1) {
            Some(next) => self.next = next,
            None => self.break_chain(),
        }
        Ok(link.index)
    }
}

#[cfg(test)]
mod tests;
