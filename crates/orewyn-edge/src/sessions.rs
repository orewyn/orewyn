//! The players in play, by ID, so that a player has one connection.
//!
//! When a player logs in again, the earlier connection ends with
//! `multiplayer.disconnect.duplicate_login`, as on the vanilla server. The
//! kernel hears of each player exactly once: the join of the new connection
//! replaces the old one, and the old connection reports no leave after it
//! ([ADR 0152](../../../docs/adr/0152-security-standards-and-their-guard-rails.md)).

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use orewyn_protocol::Uuid;
use tokio_util::sync::CancellationToken;

/// The connection of each player in play.
#[derive(Debug, Default)]
pub(crate) struct Sessions {
    /// The serial of each player's connection and the token that ends it.
    current: Mutex<BTreeMap<Uuid, (u64, CancellationToken)>>,
}

/// One connection's entry in [`Sessions`].
#[derive(Debug)]
pub(crate) struct Session<'a> {
    sessions: &'a Sessions,
    player: Uuid,
    serial: u64,
    replaced: CancellationToken,
}

impl Sessions {
    /// Makes this connection the player's connection and ends an earlier
    /// one. `joined` tells the kernel; it runs before any other connection
    /// of the player can report, so the kernel sees the events in order.
    pub(crate) fn begin<T>(&self, player: Uuid, joined: impl FnOnce() -> T) -> (Session<'_>, T) {
        let replaced = CancellationToken::new();
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        let serial = current
            .get(&player)
            .map_or(0, |(serial, _)| serial.wrapping_add(1));
        if let Some((_, old)) = current.insert(player, (serial, replaced.clone())) {
            old.cancel();
        }
        let out = joined();
        drop(current);
        let session = Session {
            sessions: self,
            player,
            serial,
            replaced,
        };
        (session, out)
    }
}

impl Session<'_> {
    /// Cancelled when the player logged in again on another connection.
    pub(crate) fn replaced(&self) -> CancellationToken {
        self.replaced.clone()
    }

    /// Ends the connection. `left` tells the kernel, unless a newer
    /// connection took the player over: then the kernel already replaced
    /// this one, and a leave would remove the new one.
    pub(crate) fn end(self, left: impl FnOnce()) {
        let mut current = self
            .sessions
            .current
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if current
            .get(&self.player)
            .is_some_and(|(s, _)| *s == self.serial)
        {
            current.remove(&self.player);
            left();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_login_ends_the_first_and_only_the_last_reports_the_leave() {
        let sessions = Sessions::default();
        let player = Uuid::from_u128(7);
        let mut log = Vec::new();
        let (first, ()) = sessions.begin(player, || log.push("join 1"));
        assert!(!first.replaced().is_cancelled());
        let (second, ()) = sessions.begin(player, || log.push("join 2"));
        assert!(first.replaced().is_cancelled());
        assert!(!second.replaced().is_cancelled());
        first.end(|| log.push("leave 1"));
        second.end(|| log.push("leave 2"));
        assert_eq!(log, ["join 1", "join 2", "leave 2"]);
        // The player can come back, and other players are not touched.
        let (third, ()) = sessions.begin(player, || ());
        let (other, ()) = sessions.begin(Uuid::from_u128(8), || ());
        assert!(!third.replaced().is_cancelled());
        assert!(!other.replaced().is_cancelled());
    }
}
