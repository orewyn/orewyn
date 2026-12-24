//! The schedule of every simulated player: a pure function of the scenario,
//! the seed, the size and the player's index.

use std::collections::BTreeMap;

use crate::model::StableHasher;

use crate::tools::bench::behaviour::Behaviour;
use crate::tools::bench::error::BenchError;
use crate::tools::bench::rng::SplitMix64;
use crate::tools::bench::scenario::Scenario;

mod expand;
use expand::{arrival, expand};

/// What a player does at a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Join; `cycle` makes the name of a rejoin new.
    Join {
        /// How many times the behaviour started over.
        cycle: u32,
    },
    /// Close the connection.
    Leave,
    /// Status and ping on a new connection.
    Ping,
    /// Send `burst` packets of `SEND_NAMES[packet]`, with fields from `seed`.
    Send {
        /// Index into [`crate::tools::testclient::SEND_NAMES`].
        packet: usize,
        /// Seed of the field values.
        seed: u64,
        /// How many.
        burst: u32,
    },
    /// One step of the random walk.
    Move {
        /// Seed of the step.
        seed: u64,
        /// Blocks between the homes of neighbouring players; 0 for none.
        spread: u32,
        /// Blocks to fly along x at each move; 0 for the random walk.
        fly: u32,
        /// Walk on the floor, out from the spawn point and back.
        stroll: bool,
    },
}

/// One simulated player's script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The group in the scenario.
    pub group: usize,
    /// The index in the group.
    pub index: u64,
    /// `(tick, action)`, in tick order.
    pub actions: Vec<(u32, Action)>,
}

impl Plan {
    /// The player's name for a join in `cycle`.
    #[must_use]
    pub fn name(&self, cycle: u32) -> String {
        format!("b{}p{}c{cycle}", self.group, self.index)
    }
}

/// The plans of every player of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    /// One plan for each player.
    pub plans: Vec<Plan>,
    /// The last tick of the run.
    pub horizon: u32,
}

impl Schedule {
    /// Builds the schedule of `scenario` at `size`.
    ///
    /// # Errors
    ///
    /// Fails if a group names a behaviour that does not exist, or a name
    /// would be longer than a player name may be.
    pub fn build(
        scenario: &Scenario,
        behaviours: &BTreeMap<String, Behaviour>,
        size: u64,
    ) -> Result<Self, BenchError> {
        let horizon = scenario.total_ticks();
        let mut plans = Vec::new();
        for (g, group) in scenario.group.iter().enumerate() {
            let behaviour = behaviours.get(&group.behaviour).ok_or_else(|| {
                BenchError::Format(format!(
                    "scenario {}: no behaviour {:?}",
                    scenario.id, group.behaviour
                ))
            })?;
            let count = group.count.eval(size);
            let burst = group.burst.as_ref().map(|b| b.eval(size));
            for index in 0..count {
                let mut rng = SplitMix64::for_player(scenario.seed, g, index);
                let start = arrival(&group.arrive, index, count, &mut rng);
                let mut actions = expand(behaviour, start, horizon, burst, &mut rng);
                actions.sort_by_key(|(t, _)| *t);
                let plan = Plan {
                    group: g,
                    index,
                    actions,
                };
                if plan.name(horizon).len() > 16 {
                    return Err(BenchError::Limit(format!(
                        "player {index} of group {g} would need a name over 16 characters"
                    )));
                }
                plans.push(plan);
            }
        }
        Ok(Self { plans, horizon })
    }

    /// The hash of the whole schedule, so that two runs can show that they
    /// sent the same one.
    #[must_use]
    pub fn hash(&self) -> u64 {
        let mut h = StableHasher::new();
        h.u64(u64::from(self.horizon));
        for p in &self.plans {
            h.u64(p.group as u64).u64(p.index);
            for (tick, a) in &p.actions {
                h.u64(u64::from(*tick));
                hash_action(&mut h, *a);
            }
        }
        h.finish()
    }

    /// Total actions of every player.
    #[must_use]
    pub fn action_count(&self) -> usize {
        self.plans.iter().map(|p| p.actions.len()).sum()
    }
}

fn hash_action(h: &mut StableHasher, a: Action) {
    match a {
        Action::Join { cycle } => h.u64(1).u64(u64::from(cycle)),
        Action::Leave => h.u64(2),
        Action::Ping => h.u64(3),
        Action::Send {
            packet,
            seed,
            burst,
        } => h.u64(4).u64(packet as u64).u64(seed).u64(u64::from(burst)),
        Action::Move {
            seed,
            spread,
            fly,
            stroll,
        } => h
            .u64(if stroll { 6 } else { 5 })
            .u64(seed)
            .u64(u64::from(spread))
            .u64(u64::from(fly)),
    };
}

#[cfg(test)]
mod tests;
