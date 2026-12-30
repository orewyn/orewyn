//! The swarm of the tests: many simulated players that follow a scripted
//! [`Behaviour`] against a running instance, one async task each on the caller's
//! Tokio runtime. A failure of one player ends that player only. It knows Java
//! packets only through `orewyn-testclient`.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, reason = "tests fail loudly"))]

mod behaviour;
mod builtin;
mod error;
mod load;
mod observed;
mod player;
mod rng;
mod schedule;

use crate::clock::{self, Clock as _, SystemClock};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::time::Duration;

pub use behaviour::{Behaviour, Step};
pub use builtin::behaviours;
pub use error::SwarmError;
pub use load::{Arrival, Load};
pub use observed::{CodecFailure, Observed};
use player::TICK;

use schedule::Schedule;

/// Time the tasks get to start before tick 0.
const LEAD: Duration = Duration::from_millis(200);
/// Open files that the swarm keeps for itself.
const SPARE_FILES: u64 = 128;

/// Settings of a swarm.
#[derive(Debug, Clone, Copy, Default)]
pub struct Swarm {
    verify_codecs: bool,
}

impl Swarm {
    /// A swarm with the default settings.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            verify_codecs: false,
        }
    }

    /// Makes every player check that each packet it receives decodes and
    /// encodes again to the same bytes.
    #[must_use]
    pub const fn verify_codecs(mut self, on: bool) -> Self {
        self.verify_codecs = on;
        self
    }

    /// Runs `players` of `load` against `addr` with the built-in behaviours.
    ///
    /// # Errors
    ///
    /// Fails if the load names an unknown behaviour or there are more players
    /// than the open files the system allows.
    pub async fn run(addr: SocketAddr, load: &Load, players: u64) -> Result<Observed, SwarmError> {
        Self::new()
            .run_with(addr, load, &behaviours(), players)
            .await
    }

    /// Runs `players` of `load` with these behaviours.
    ///
    /// # Errors
    ///
    /// As [`Swarm::run`].
    pub async fn run_with(
        &self,
        addr: SocketAddr,
        load: &Load,
        behaviours: &BTreeMap<String, Behaviour>,
        players: u64,
    ) -> Result<Observed, SwarmError> {
        let schedule = Schedule::build(load, behaviours, players)?;
        check_files(schedule.plans.len())?;
        let start = SystemClock.now() + LEAD;
        let end = start + TICK * schedule.horizon;
        let shared = player::Shared {
            addr,
            start,
            end,
            verify: self.verify_codecs,
        };
        let hash = schedule.hash();
        let players = schedule.plans.len();
        let mut tasks = tokio::task::JoinSet::new();
        for plan in schedule.plans {
            tasks.spawn(player::run(plan, shared));
        }
        let mut seen = Observed {
            players,
            schedule_hash: hash,
            ..Observed::default()
        };
        while let Some(done) = tasks.join_next().await {
            match done {
                Ok(report) => seen.merge(report),
                Err(_) => seen.failed_players += 1,
            }
        }
        // Every run lasts to the end of the schedule, even with no players.
        clock::sleep_until(end).await;
        Ok(seen)
    }
}

/// Raises the open-file limit as far as the platform permits and fails fast
/// when `players` need more.
fn check_files(players: usize) -> Result<(), SwarmError> {
    let wanted = players as u64 * 2 + SPARE_FILES;
    let have = rlimit::increase_nofile_limit(wanted.max(65_536)).unwrap_or(1024);
    if wanted > have {
        return Err(SwarmError::Limit(format!(
            "{players} players need about {wanted} open files, and the limit is {have}: \
             raise it with `ulimit -n {wanted}` or run fewer players"
        )));
    }
    Ok(())
}
