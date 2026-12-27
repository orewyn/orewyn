//! The players in play, by ID, so that a player has one connection.
//!
//! When a player logs in again, the earlier connection ends with
//! `multiplayer.disconnect.duplicate_login`, as on the vanilla server. The
//! kernel hears of each player exactly once: the join of the new connection
//! replaces the old one, and the old connection reports no leave after it
//! ([ADR-0116](../../../docs/adr/ADR-0116-security-standards-and-their-guard-rails.md)).

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::protocol::Uuid;
use tokio_util::sync::CancellationToken;

/// The connection of each player in play. A proxy has one table for the edges
/// of all its game instances, so a connection is also known by the game that it
/// is on ([ADR-0294](../../../docs/adr/ADR-0294-switching-instances.md)).
#[derive(Debug, Default)]
pub(crate) struct Sessions {
    current: Mutex<BTreeMap<Uuid, Current>>,
}

#[derive(Debug)]
struct Current {
    serial: u64,
    /// The game instance whose kernel has the player, `None` between two.
    game: Option<Uuid>,
    replaced: CancellationToken,
}

/// One connection's entry in [`Sessions`].
#[derive(Debug)]
pub(crate) struct Session<'a> {
    sessions: &'a Sessions,
    player: Uuid,
    serial: u64,
    game: Option<Uuid>,
    replaced: CancellationToken,
}

impl Sessions {
    /// Makes this connection the player's connection and ends an earlier
    /// one. `joined` tells the kernel of `game`; it runs before any other
    /// connection of the player can report, so the kernel sees the events in
    /// order.
    pub(crate) fn begin<T>(
        &self,
        player: Uuid,
        game: Uuid,
        joined: impl FnOnce() -> T,
    ) -> (Session<'_>, T) {
        let replaced = CancellationToken::new();
        let mut current = self.lock();
        let serial = current
            .get(&player)
            .map_or(0, |old| old.serial.wrapping_add(1));
        let new = Current {
            serial,
            game: Some(game),
            replaced: replaced.clone(),
        };
        if let Some(old) = current.insert(player, new) {
            old.replaced.cancel();
        }
        let out = joined();
        drop(current);
        let session = Session {
            sessions: self,
            player,
            serial,
            game: Some(game),
            replaced,
        };
        (session, out)
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<Uuid, Current>> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Session<'_> {
    /// Cancelled when the player logged in again on another connection.
    pub(crate) fn replaced(&self) -> CancellationToken {
        self.replaced.clone()
    }

    /// The player leaves the game instance that they are on, and keeps the
    /// connection. `left` tells its kernel.
    pub(crate) fn leave(&mut self, left: impl FnOnce()) {
        let mut current = self.sessions.lock();
        let game = self.game.take();
        match current.get_mut(&self.player) {
            Some(now) if now.serial == self.serial => {
                now.game = None;
                left();
            }
            // A newer connection on the same game took the player over there.
            Some(now) if now.game == game => {}
            _ => left(),
        }
    }

    /// The player is on `game` now. `None`, without a call of `joined`, when a
    /// newer connection took the player over meanwhile.
    pub(crate) fn arrive<T>(&mut self, game: Uuid, joined: impl FnOnce() -> T) -> Option<T> {
        let mut current = self.sessions.lock();
        let now = current.get_mut(&self.player)?;
        (now.serial == self.serial).then(|| {
            now.game = Some(game);
            self.game = Some(game);
            joined()
        })
    }

    /// Ends the connection. `left` tells the kernel, unless a newer
    /// connection took the player over on the same game instance: then the
    /// kernel already replaced this one, and a leave would remove the new one.
    pub(crate) fn end(mut self, left: impl FnOnce()) {
        if self.game.is_some() {
            self.leave(left);
        }
        let mut current = self.sessions.lock();
        if current
            .get(&self.player)
            .is_some_and(|now| now.serial == self.serial)
        {
            current.remove(&self.player);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: Uuid = Uuid::from_u128(1);

    #[test]
    fn a_second_login_ends_the_first_and_only_the_last_reports_the_leave() {
        let sessions = Sessions::default();
        let player = Uuid::from_u128(7);
        let mut log = Vec::new();
        let (first, ()) = sessions.begin(player, GAME, || log.push("join 1"));
        assert!(!first.replaced().is_cancelled());
        let (second, ()) = sessions.begin(player, GAME, || log.push("join 2"));
        assert!(first.replaced().is_cancelled());
        assert!(!second.replaced().is_cancelled());
        first.end(|| log.push("leave 1"));
        second.end(|| log.push("leave 2"));
        assert_eq!(log, ["join 1", "join 2", "leave 2"]);
        // The player can come back, and other players are not touched.
        let (third, ()) = sessions.begin(player, GAME, || ());
        let (other, ()) = sessions.begin(Uuid::from_u128(8), GAME, || ());
        assert!(!third.replaced().is_cancelled());
        assert!(!other.replaced().is_cancelled());
    }

    #[test]
    fn a_player_who_switched_leaves_each_game_once() {
        let sessions = Sessions::default();
        let (player, other) = (Uuid::from_u128(7), Uuid::from_u128(2));
        let mut log = Vec::new();
        let (mut first, ()) = sessions.begin(player, GAME, || ());
        first.leave(|| log.push("left 1"));
        assert_eq!(first.arrive(other, || log.push("join 2")), Some(()));
        // A login on another game ends this one, which must still leave its own.
        let (mut second, ()) = sessions.begin(player, GAME, || ());
        assert_eq!(first.arrive(GAME, || log.push("never")), None);
        first.end(|| log.push("left 2"));
        second.leave(|| log.push("left 3"));
        second.end(|| log.push("never"));
        assert_eq!(log, ["left 1", "join 2", "left 2", "left 3"]);
    }
}
