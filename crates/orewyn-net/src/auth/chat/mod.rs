//! Signed chat as the vanilla 26.4.1 server checks and relays it
//! ([ADR-2622](../../../../docs/adr/ADR-2622-signed-chat-is-relayed.md)).
//! No packet types live here.
//!
//! A player announces a chat session: an RSA key that Mojang signed. Each
//! message is signed with it and names its place in a chain and the messages
//! the player last saw. The server checks the signatures of the player who
//! speaks, and keeps for each reader what that client knows.

mod cache;
#[cfg(feature = "instance")]
mod chain;
#[cfg(feature = "instance")]
mod key;
mod last_seen;

use uuid::Uuid;

pub use cache::{CACHE_SLOTS, SignatureCache};
#[cfg(feature = "instance")]
pub use chain::{Chain, ChatError};
#[cfg(feature = "instance")]
pub use key::{ChatSession, rsa_sha256_signed, session_key_is_signed};
pub use last_seen::{LastSeen, LastSeenError, MAX_TRACKED, WINDOW, checksum};

/// The signature of one chat message: RSA with a 2048-bit key.
pub type Signature = [u8; 256];

/// The place of a message in the chain of its sender.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link {
    /// Who signs.
    pub sender: Uuid,
    /// The chat session.
    pub session: Uuid,
    /// The place in the chain, from 0.
    pub index: i32,
}

/// What a player signs, apart from the place in the chain.
#[derive(Debug, Clone, Copy)]
pub struct Body<'a> {
    /// When the message was written, in milliseconds since 1970.
    pub timestamp: i64,
    /// The random salt of the message.
    pub salt: i64,
    /// The text.
    pub content: &'a str,
    /// The signatures of the messages the player saw last.
    pub last_seen: &'a [Signature],
}

/// The bytes that a message signature covers. The time goes in as whole
/// seconds.
#[must_use]
pub fn signed_data(link: &Link, body: &Body<'_>) -> Vec<u8> {
    // Both lengths are bounded by the packet, far below `i32::MAX`.
    let length = |n: usize| i32::try_from(n).unwrap_or(i32::MAX).to_be_bytes();
    let mut out = Vec::new();
    out.extend_from_slice(&1_i32.to_be_bytes());
    out.extend_from_slice(link.sender.as_bytes());
    out.extend_from_slice(link.session.as_bytes());
    out.extend_from_slice(&link.index.to_be_bytes());
    out.extend_from_slice(&body.salt.to_be_bytes());
    out.extend_from_slice(&body.timestamp.div_euclid(1000).to_be_bytes());
    out.extend_from_slice(&length(body.content.len()));
    out.extend_from_slice(body.content.as_bytes());
    out.extend_from_slice(&length(body.last_seen.len()));
    out.extend_from_slice(body.last_seen.as_flattened());
    out
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::{Body, Link, signed_data};

    #[test]
    fn the_signed_data_holds_each_field_in_the_order_of_vanilla() {
        let link = Link {
            sender: Uuid::from_bytes([1; 16]),
            session: Uuid::from_bytes([2; 16]),
            index: 3,
        };
        let last_seen = [[7; 256], [8; 256]];
        let body = Body {
            timestamp: 5999,
            salt: 4,
            content: "é",
            last_seen: &last_seen,
        };
        let mut expected = vec![0, 0, 0, 1];
        expected.extend([1; 16]);
        expected.extend([2; 16]);
        expected.extend([0, 0, 0, 3]);
        expected.extend([0, 0, 0, 0, 0, 0, 0, 4]);
        expected.extend([0, 0, 0, 0, 0, 0, 0, 5]);
        expected.extend([0, 0, 0, 2, 0xc3, 0xa9]);
        expected.extend([0, 0, 0, 2]);
        expected.extend([7; 256]);
        expected.extend([8; 256]);
        assert_eq!(signed_data(&link, &body), expected);
    }

    #[test]
    fn a_time_before_1970_rounds_down_to_its_second() {
        let link = Link {
            sender: Uuid::nil(),
            session: Uuid::nil(),
            index: 0,
        };
        let body = Body {
            timestamp: -1,
            salt: 0,
            content: "",
            last_seen: &[],
        };
        let data = signed_data(&link, &body);
        assert_eq!(data.get(48..56), Some((-1_i64).to_be_bytes().as_slice()));
    }
}
