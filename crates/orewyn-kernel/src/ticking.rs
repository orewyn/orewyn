//! How fast the instance ticks and whether the game stands still, as vanilla's `/tick` sets it
//! ([ADR-0646](../../../docs/adr/ADR-0646-plugins-control-the-ticks.md)).
//! None of it is saved: an instance starts at [`NORMAL_RATE`] and not frozen.

pub use crate::kernel::instance_facts::operations::{InstanceOp, StartArea};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use crate::model::PlayerCommand;
use crate::model::time::TimeShown;

use crate::kernel::due::Held;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The ticks a second that vanilla and its clients assume.
pub(crate) const NORMAL_RATE: f32 = 20.0;

/// What a plugin asks of the ticks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TickChange {
    /// Ticks a second, 1 to 10000.
    Rate(f32),
    /// Whether the game stands still.
    Frozen(bool),
    /// Runs this many ticks of a frozen game; 0 ends the step.
    Step(u32),
    /// Runs this many ticks as fast as the machine can; 0 ends the sprint.
    Sprint(u32),
}

/// What the ticks are set to now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TickSettings {
    /// Ticks a second that the instance aims for.
    pub rate: f32,
    /// Whether the game is set to stand still.
    pub frozen: bool,
    /// Ticks of a step that have not run.
    pub step: u32,
    /// Ticks of a sprint that have not run.
    pub sprint: u32,
}

impl Default for TickSettings {
    fn default() -> Self {
        Self {
            rate: NORMAL_RATE,
            frozen: false,
            step: 0,
            sprint: 0,
        }
    }
}

impl TickSettings {
    fn apply(&mut self, change: TickChange) {
        match change {
            TickChange::Rate(rate) => self.rate = rate,
            TickChange::Frozen(frozen) => {
                self.frozen = frozen;
                // As vanilla, only freezing ends a step and a sprint.
                if frozen {
                    self.step = 0;
                    self.sprint = 0;
                }
            }
            // As vanilla, only a frozen game steps.
            TickChange::Step(ticks) => self.step = if self.frozen { ticks } else { 0 },
            TickChange::Sprint(ticks) => self.sprint = ticks,
        }
    }

    /// Whether clients see a game that stands still. A sprint runs a frozen game.
    fn stands(self) -> bool {
        self.frozen && self.sprint == 0
    }

    /// Takes the tick that starts now from the sprint or the step; whether the game runs in it.
    fn take(&mut self) -> bool {
        if self.sprint > 0 {
            self.sprint -= 1;
            return true;
        }
        // As vanilla, a step also counts down in a game that was unfrozen during it.
        let stepped = self.step > 0;
        self.step = self.step.saturating_sub(1);
        !self.frozen || stepped
    }
}

/// The ticks of the instance, and what each client was told of them.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ticking {
    pub(crate) set: TickSettings,
    /// Whether the game stands still in this tick.
    stands: bool,
    /// The world in which each player was last told, and what.
    told: BTreeMap<EntityId, (String, u32, bool)>,
}

impl Ticking {
    /// Whether the game stands still in this tick: only players and plugins act.
    pub(crate) fn stands(&self) -> bool {
        self.stands
    }

    /// What a client is told of the ticks as they are now: the step for
    /// [`Held::TickStep`], else the rate and whether the game stands still.
    pub(crate) fn shown(&self, held: Held) -> TimeShown {
        if held == Held::TickStep {
            return TimeShown::Step(self.set.step);
        }
        TimeShown::Ticking {
            rate: self.set.rate,
            frozen: self.set.stands(),
        }
    }
}

impl State {
    /// Applies what a plugin asked for.
    pub(crate) fn change_ticks(&mut self, change: TickChange) {
        Arc::make_mut(&mut self.ticking).set.apply(change);
        if let TickChange::Step(_) = change {
            let step = PlayerCommand::Time(TimeShown::Step(self.ticking.set.step));
            let players: Vec<EntityId> = self.players.values().copied().collect();
            for player in players {
                self.send_unrecorded(player, step.clone());
            }
        }
    }

    /// Decides whether the game runs in this tick.
    pub(crate) fn start_game_tick(&mut self) {
        let ticking = Arc::make_mut(&mut self.ticking);
        ticking.stands = !ticking.set.take();
    }

    /// Tells each player the rate and whether the game stands still, when that changed or the
    /// player entered a world, whose client starts at the normal rate.
    pub(crate) fn show_ticking(&mut self) {
        let (rate, frozen) = (self.ticking.set.rate, self.ticking.set.stands());
        let normal = rate.to_bits() == NORMAL_RATE.to_bits() && !frozen;
        Arc::make_mut(&mut self.ticking)
            .told
            .retain(|player, _| self.members.contains_key(player));
        let due: Vec<(EntityId, String)> = self
            .members
            .iter()
            .filter(|(player, world)| match self.ticking.told.get(player) {
                Some((told, r, f)) => told != *world || (*r, *f) != (rate.to_bits(), frozen),
                None => !normal,
            })
            .map(|(&player, world)| (player, world.clone()))
            .collect();
        for (player, world) in due {
            self.send_unrecorded(
                player,
                PlayerCommand::Time(TimeShown::Ticking { rate, frozen }),
            );
            Arc::make_mut(&mut self.ticking)
                .told
                .insert(player, (world, rate.to_bits(), frozen));
        }
    }

    /// How long the loop waits between the starts of two ticks: nothing while it sprints.
    pub(crate) fn tick_interval(&self) -> Duration {
        let set = self.ticking.set;
        if set.sprint > 0 || self.stats.pace().skipping() {
            Duration::ZERO
        } else {
            self.cfg.tick.mul_f32(NORMAL_RATE / set.rate)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ran(set: &mut TickSettings, ticks: usize) -> Vec<bool> {
        (0..ticks).map(|_| set.take()).collect()
    }

    #[test]
    fn a_frozen_game_runs_only_the_ticks_of_a_step_or_a_sprint() {
        let mut set = TickSettings::default();
        set.apply(TickChange::Step(3));
        assert_eq!(set.step, 0, "only a frozen game steps");
        set.apply(TickChange::Frozen(true));
        set.apply(TickChange::Step(2));
        assert_eq!(ran(&mut set, 3), [true, true, false]);
        set.apply(TickChange::Sprint(1));
        assert!(!set.stands());
        assert_eq!(ran(&mut set, 2), [true, false]);
        assert!(set.stands(), "a sprint does not unfreeze");
        set.apply(TickChange::Sprint(9));
        set.apply(TickChange::Frozen(true));
        assert_eq!(set.sprint, 0, "freezing ends a sprint");
    }

    #[test]
    fn unfreezing_leaves_a_sprint_and_a_step_running() {
        let mut set = TickSettings::default();
        set.apply(TickChange::Frozen(true));
        set.apply(TickChange::Step(5));
        set.apply(TickChange::Sprint(9));
        set.apply(TickChange::Frozen(false));
        assert_eq!((set.frozen, set.step, set.sprint), (false, 5, 9));
        set.apply(TickChange::Sprint(0));
        assert_eq!(ran(&mut set, 2), [true, true]);
        assert_eq!(set.step, 3, "a step counts down in a running game");
    }
}
