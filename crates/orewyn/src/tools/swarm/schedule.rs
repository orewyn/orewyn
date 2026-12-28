//! The schedule of every simulated player: a pure function of the load and
//! the player's index.

use std::collections::BTreeMap;

use crate::model::StableHasher;

use super::behaviour::Behaviour;
use super::error::SwarmError;
use super::load::Load;
use super::rng::SplitMix64;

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
    },
}

/// One simulated player's script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The index in the swarm.
    pub index: u64,
    /// `(tick, action)`, in tick order.
    pub actions: Vec<(u32, Action)>,
}

impl Plan {
    /// The player's name for a join in `cycle`.
    #[must_use]
    pub fn name(&self, cycle: u32) -> String {
        format!("b{}c{cycle}", self.index)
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
    /// Builds the schedule of `players` of `load`.
    ///
    /// # Errors
    ///
    /// Fails if the load names a behaviour that does not exist, or a name
    /// would be longer than a player name may be.
    pub fn build(
        load: &Load,
        behaviours: &BTreeMap<String, Behaviour>,
        players: u64,
    ) -> Result<Self, SwarmError> {
        let horizon = load.ticks;
        let behaviour = behaviours
            .get(&load.behaviour)
            .ok_or_else(|| SwarmError::Format(format!("no behaviour {:?}", load.behaviour)))?;
        let mut plans = Vec::new();
        for index in 0..players {
            let mut rng = SplitMix64::for_player(load.seed, index);
            let start = arrival(load.arrive, index, players, &mut rng);
            let mut actions = expand(behaviour, start, horizon, load.burst, &mut rng);
            actions.sort_by_key(|(t, _)| *t);
            let plan = Plan { index, actions };
            if plan.name(horizon).len() > 16 {
                return Err(SwarmError::Limit(format!(
                    "player {index} would need a name over 16 characters"
                )));
            }
            plans.push(plan);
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
            h.u64(p.index);
            for (tick, a) in &p.actions {
                h.u64(u64::from(*tick));
                hash_action(&mut h, *a);
            }
        }
        h.finish()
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
        Action::Move { seed } => h.u64(5).u64(seed),
    };
}

#[cfg(test)]
mod tests;
