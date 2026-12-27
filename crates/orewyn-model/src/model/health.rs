//! How healthy one player's connection was in one tick, in neutral figures that name
//! no packet type ([ADR-0485](../../../docs/adr/ADR-0485-connection-health.md)).

use serde::{Deserialize, Serialize};

/// The figures of one connection since the last tick that had any. Every count
/// saturates, and the packet budget bounds what a client can add to one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct ConnectionHealth {
    /// Packets that say where the player is or looks.
    pub moves: u32,
    /// Packets that act in the world: swing, attack, use, dig and input.
    pub actions: u32,
    /// Packets about a screen: the inventory, containers, menus and dialogs.
    pub screens: u32,
    /// Chat messages, commands and requests for completions.
    pub chat: u32,
    /// Answers to what the instance asked, such as keep-alives and teleports.
    pub replies: u32,
    /// Every other packet.
    pub other: u32,
    /// The bytes of those packets, after decompression.
    pub bytes: u32,
    /// The most packets that arrived together.
    pub burst: u32,
    /// Moves that were dropped: the client had not yet taken its new position.
    pub stale_moves: u32,
    /// Keep-alive answers that were dropped: nothing asked for them.
    pub unasked_replies: u32,
    /// Packets that were dropped: a value is not a finite number, or a position is
    /// outside the range of the world.
    pub invalid: u32,
    /// The share of the packet budget that is used up, 0 to 100.
    pub budget_used: u32,
    /// The round trip of the last answered keep-alive, in milliseconds.
    pub round_trip_ms: Option<u32>,
    /// How long the keep-alive that is not answered yet has waited, in milliseconds.
    pub waiting_ms: u32,
}

impl ConnectionHealth {
    /// The packets of every kind.
    #[must_use]
    pub fn packets(&self) -> u32 {
        [
            self.moves,
            self.actions,
            self.screens,
            self.chat,
            self.replies,
            self.other,
        ]
        .iter()
        .fold(0, |sum, n| sum.saturating_add(*n))
    }

    /// Adds what was read after `self`.
    pub fn add(&mut self, later: &Self) {
        for (sum, more) in [
            (&mut self.moves, later.moves),
            (&mut self.actions, later.actions),
            (&mut self.screens, later.screens),
            (&mut self.chat, later.chat),
            (&mut self.replies, later.replies),
            (&mut self.other, later.other),
            (&mut self.bytes, later.bytes),
            (&mut self.stale_moves, later.stale_moves),
            (&mut self.unasked_replies, later.unasked_replies),
            (&mut self.invalid, later.invalid),
        ] {
            *sum = sum.saturating_add(more);
        }
        self.burst = self.burst.max(later.burst);
        self.budget_used = later.budget_used;
        self.round_trip_ms = later.round_trip_ms.or(self.round_trip_ms);
        self.waiting_ms = later.waiting_ms;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_add_up_and_saturate_and_a_burst_is_the_largest() {
        let mut sum = ConnectionHealth {
            moves: u32::MAX,
            burst: 5,
            ..ConnectionHealth::default()
        };
        let later = ConnectionHealth {
            moves: 1,
            chat: 2,
            burst: 3,
            budget_used: 7,
            ..ConnectionHealth::default()
        };
        sum.add(&later);
        assert_eq!(
            (sum.moves, sum.chat, sum.burst, sum.budget_used),
            (u32::MAX, 2, 5, 7)
        );
        assert_eq!(sum.packets(), u32::MAX);
    }
}
