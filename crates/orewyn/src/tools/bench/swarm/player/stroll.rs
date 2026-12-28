//! Where a player moves to, and the walk of the `stroll` move: on the floor, at the pace of a
//! player.

use super::Player;

/// The blocks of one move; vanilla walks 0.216 a tick.
const PACE: f64 = 0.2;
/// The moves out before the walk turns back.
const OUT: u32 = 100;
/// The angle between the ways of two players: the golden angle, so that any
/// number of them spreads evenly.
const TURN: f64 = 2.399_963_229_728_653;

impl Player {
    /// The index of this player in its group, for where it goes.
    pub(super) fn index(&self) -> f64 {
        f64::from(u32::try_from(self.plan.index).unwrap_or(u32::MAX))
    }

    /// Says where the player is now, if it is connected.
    pub(super) async fn move_to(&mut self, x: f64, y: f64, z: f64) {
        let Some(c) = self.client.as_mut() else {
            return;
        };
        if let Err(e) = c.move_to(x, y, z).await {
            self.fail(&e);
        }
    }

    /// One more step out from the spawn point, or back to it.
    pub(super) async fn stroll(&mut self) {
        self.flown += 1;
        let along = self.flown % (2 * OUT);
        let far = PACE * f64::from(along.min(2 * OUT - along));
        let way = TURN * self.index();
        let (x, z) = (0.5 + far * way.cos(), 0.5 + far * way.sin());
        self.move_to(x, 64.0, z).await;
    }
}
