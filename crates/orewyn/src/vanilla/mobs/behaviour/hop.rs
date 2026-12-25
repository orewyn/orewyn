//! Moving by hops, as `Rabbit`'s move and jump controls of 26.4.1: it stands between two hops,
//! longer when it walks than when it runs.

use orewyn_shared::world::physics::Drive;

/// The ticks that it stands after a hop, and after a hop of a run.
const REST: u32 = 10;
const RUSH: u32 = 3;
/// The speed modifier from which it runs.
const RUNS: f32 = 2.2;
/// The jump strength up a block, of a stroll and of anything faster.
const CLIMB: f32 = 0.5;
const SLOW: f32 = 0.2;
const QUICK: f32 = 0.3;

#[derive(Default)]
pub(super) struct Hop {
    rest: u32,
    airborne: bool,
}

impl Hop {
    /// One tick of a mob that walks at the speed modifier `pace`, when `walks`. Returns the
    /// strength of the hop that it starts, and takes the steps out of `drive` while it stands.
    pub(super) fn step(
        &mut self,
        on_ground: bool,
        walks: bool,
        pace: f32,
        drive: &mut Drive,
    ) -> Option<f32> {
        self.rest = self.rest.saturating_sub(1);
        if on_ground && self.airborne {
            self.rest = if pace < RUNS { REST } else { RUSH };
        }
        self.airborne = !on_ground;
        if !on_ground || !walks {
            return None;
        }
        let climbs = drive.jump;
        drive.jump = self.rest == 0;
        if !drive.jump {
            (drive.ahead, drive.side) = (0.0, 0.0);
            return None;
        }
        Some(match (climbs, pace <= 0.6) {
            (true, _) => CLIMB,
            (false, true) => SLOW,
            (false, false) => QUICK,
        })
    }
}
