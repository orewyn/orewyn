//! What the kernel keeps of the moves of the players: the work that checking them took in this
//! tick, and the places that they went through since blocks last looked at them.

use std::collections::BTreeMap;

use super::budget::TickMoves;
use crate::kernel::split::{Part, Split};
use crate::kernel::store::EntityId;
use crate::model::Movement;

/// The most places of a player that are kept between two sweeps. A client sends one move in a
/// tick, and more only after a lag.
const MAX_WAY: usize = 8;

/// The moves of each player.
#[derive(Default)]
pub(crate) struct Moves {
    pub(super) checked: BTreeMap<EntityId, TickMoves>,
    /// The places that each player moved to since the last sweep, in order. A move can be
    /// taken in between the steps of a tick, so this outlives the tick that it came in.
    ways: BTreeMap<EntityId, Vec<[f64; 3]>>,
}

impl Moves {
    /// A new tick: its moves have all their work to spend.
    pub(crate) fn new_tick(&mut self) {
        self.checked.clear();
    }

    /// Notes that a move took `player` to `at`. Past [`MAX_WAY`], the last place makes
    /// room, so the way to where the player is stays.
    pub(crate) fn went(&mut self, player: EntityId, at: [f64; 3]) {
        let way = self.ways.entry(player).or_default();
        way.truncate(MAX_WAY - 1);
        way.push(at);
    }

    /// Notes the place of a move that a later one replaces before it applies.
    pub(crate) fn replaced(&mut self, player: EntityId, before: &Movement, after: &Movement) {
        if let (Some(at), Some(_)) = (before.position, after.position) {
            self.went(player, at);
        }
    }

    /// The places that `player` moved to since the last sweep.
    pub(crate) fn way(&self, player: EntityId) -> &[[f64; 3]] {
        self.ways.get(&player).map_or(&[], Vec::as_slice)
    }

    /// The blocks have looked: the next way starts where the players are.
    pub(crate) fn swept(&mut self) {
        self.ways.clear();
    }
}

impl Split for Moves {
    fn split(&mut self, part: &Part) -> Self {
        Self {
            checked: self.checked.split(part),
            ways: self.ways.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        self.checked.join(other.checked);
        self.ways.join(other.ways);
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_WAY, Moves};
    use crate::kernel::store::EntityId;

    #[test]
    fn a_new_tick_keeps_the_way_until_it_is_swept() {
        let (mut moves, player) = (Moves::default(), EntityId(1));
        moves.went(player, [1.0, 2.0, 3.0]);
        moves.new_tick();
        assert_eq!(moves.way(player), [[1.0, 2.0, 3.0]]);
        moves.swept();
        assert!(moves.way(player).is_empty());
    }

    #[test]
    fn a_long_way_keeps_its_end() {
        let (mut moves, player) = (Moves::default(), EntityId(1));
        for x in 0..20 {
            moves.went(player, [f64::from(x), 0.0, 0.0]);
        }
        let way = moves.way(player);
        assert_eq!(way.len(), MAX_WAY);
        assert_eq!(way.last(), Some(&[19.0, 0.0, 0.0]));
    }
}
