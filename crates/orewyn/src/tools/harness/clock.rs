//! The one place that maps server ticks to scenario steps.
//!
//! The players join in one tick, which is the tick after tick [`JOIN_PHASE`]. Step 1
//! starts [`WARMUP_TICKS`] after it. So the ticks of a step, counted from the join, are the same in
//! every run. The phase of a plugin that acts every N ticks is also the same, for N that divides
//! [`JOIN_PHASE`]
//! ([ADR-0105](../../../docs/adr/ADR-0105-the-harness-files-observations-by-tick.md)).

/// Server ticks that one scenario step lasts, unless the scenario asks for every tick
/// ([`Scenario::every_tick`](crate::tools::harness::Scenario::every_tick)).
pub const STEP_TICKS: u64 = 3;
/// The kernel holds at this tick while the players join. It is the same in every run, because no
/// tick runs before they have asked to log in. `ponytail:` a plugin whose period does not divide
/// it can have another phase than on an instance. Upgrade path: a setting of the scenario.
pub const JOIN_PHASE: u64 = 20;
/// Ticks between the join and step 1: joining and placement are not part of the scenario.
const WARMUP_TICKS: u64 = STEP_TICKS * 4;
/// Ticks that the run goes on after its last step, for late effects.
const LATE_TICKS: u64 = STEP_TICKS * 2;

/// The ticks of the steps of one run.
#[derive(Debug, Clone, Copy)]
pub struct Grid {
    /// The last tick of the warm-up.
    first: u64,
    steps: u64,
    /// The steps that were over before this instance started.
    done: u64,
    /// Ticks that one step lasts.
    ticks: u64,
}

impl Grid {
    /// The grid of a run whose players join in the tick after `held`.
    #[cfg(test)]
    pub const fn new(held: u64, steps: u64) -> Self {
        Self::resumed(held, steps, 0)
    }

    /// The grid of an instance that starts after `done` steps of the run, and takes over at
    /// the next one.
    pub const fn resumed(held: u64, steps: u64, done: u64) -> Self {
        Self {
            first: held + 1 + WARMUP_TICKS,
            steps,
            done,
            ticks: STEP_TICKS,
        }
    }

    /// The same grid with steps of `ticks` ticks.
    pub const fn lasting(mut self, ticks: u64) -> Self {
        self.ticks = ticks;
        self
    }

    /// The step that tick `tick` belongs to. It is 0 in the warm-up, and the first step of a
    /// restarted instance. It is the last step for the ticks that the run waits for late effects.
    pub const fn step_of(&self, tick: u64) -> u64 {
        let mut step = self.done + tick.saturating_sub(self.first).div_ceil(self.ticks);
        // What players see while they join again is part of the run.
        if self.done > 0 && step == self.done {
            step += 1;
        }
        if step > self.steps { self.steps } else { step }
    }

    /// The last tick before step `step` starts.
    pub const fn before(&self, step: u64) -> u64 {
        self.first + step.saturating_sub(self.done + 1) * self.ticks
    }

    /// The step whose last tick is `tick`, when it is one.
    pub const fn closes(&self, tick: u64) -> Option<u64> {
        let Some(since) = tick.checked_sub(self.first) else {
            return None;
        };
        let step = since / self.ticks;
        if since % self.ticks == 0 && step >= 1 && self.done + step <= self.steps {
            Some(self.done + step)
        } else {
            None
        }
    }

    /// The last tick of the run: [`LATE_TICKS`] after the last step.
    pub const fn end(&self) -> u64 {
        self.first + (self.steps - self.done) * self.ticks + LATE_TICKS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_three_ticks_after_the_warm_up() {
        let grid = Grid::new(40, 4);
        let steps: Vec<u64> = (52..=68).map(|t| grid.step_of(t)).collect();
        assert_eq!(steps, [0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4, 4, 4, 4]);
        assert_eq!(grid.step_of(grid.before(3)), 2);
        assert_eq!(grid.step_of(grid.before(3) + 1), 3);
        let closed: Vec<(u64, u64)> = (50..=70)
            .filter_map(|t| Some((t, grid.closes(t)?)))
            .collect();
        assert_eq!(closed, [(56, 1), (59, 2), (62, 3), (65, 4)]);
    }

    #[test]
    fn a_step_of_one_tick_is_its_own() {
        let grid = Grid::new(20, 3).lasting(1);
        let steps: Vec<u64> = (32..=37).map(|t| grid.step_of(t)).collect();
        assert_eq!(steps, [0, 0, 1, 2, 3, 3]);
        assert_eq!(grid.before(3), 35);
        assert_eq!(
            [33, 34, 35, 36, 37].map(|t| grid.closes(t)),
            [None, Some(1), Some(2), Some(3), None]
        );
        assert_eq!(grid.end(), 42);
    }

    #[test]
    fn a_restarted_instance_goes_on_with_the_next_step() {
        let grid = Grid::resumed(20, 4, 2);
        assert_eq!(grid.before(3), 33);
        assert_eq!([0, 33, 34, 37].map(|t| grid.step_of(t)), [3, 3, 3, 4]);
        assert_eq!(grid.closes(36), Some(3));
        assert_eq!(grid.end(), 45);
    }
}
