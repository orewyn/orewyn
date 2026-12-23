//! The walk of the `stroll` move: on the floor, at the pace of a player.

use super::Player;

/// The blocks of one move; vanilla walks 0.216 a tick.
const PACE: f64 = 0.2;
/// The moves out before the walk turns back.
const OUT: u32 = 100;
/// The angle between the ways of two players: the golden angle, so that any
/// number of them spreads evenly.
const TURN: f64 = 2.399_963_229_728_653;

impl Player {
    /// One more step out from the spawn point, or back to it.
    pub(super) async fn stroll(&mut self) {
        self.flown += 1;
        let along = self.flown % (2 * OUT);
        let far = PACE * f64::from(along.min(2 * OUT - along));
        let way = TURN * f64::from(u32::try_from(self.plan.index).unwrap_or(u32::MAX));
        let (x, z) = (0.5 + far * way.cos(), 0.5 + far * way.sin());
        let Some(c) = self.client.as_mut() else {
            return;
        };
        if let Err(e) = c.move_to(x, 64.0, z).await {
            self.fail(&e);
        }
    }
}
