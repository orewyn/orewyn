//! orewyn and the vanilla Java server side by side on this machine, with the
//! same simulated player and the same seed
//! ([ADR-0141](../../../../docs/adr/ADR-0141-comparing-with-the-vanilla-server.md)).

mod gate;
mod phases;
mod report;
mod server;
mod setup;
mod viewer;

use std::path::PathBuf;

pub use gate::{Floors, Verdict};
pub use report::{Comparison, Row};

use crate::tools::bench::error::BenchError;
use crate::tools::bench::runner::{Build, server_binary};

/// The world seed of both sides.
pub const SEED: i64 = 1;

/// What a comparison runs with.
#[derive(Debug, Clone)]
pub struct Options {
    /// The vanilla server jar.
    pub jar: PathBuf,
    /// The folder each vanilla run starts from: EULA, settings and data pack.
    pub template: PathBuf,
    /// The `java` command.
    pub java: String,
    /// The heap limit of the JVM, such as `2G`.
    pub heap: String,
    /// Pairs of runs; the medians are compared.
    pub rounds: u32,
    /// The view distance of both sides.
    pub view_distance: u32,
    /// Players who join the warm world and stay for the idle window.
    pub players: u32,
    /// Ticks of the flight, 8 blocks each.
    pub flight_ticks: u32,
    /// The CPU cores of the server under test and of the players, such as
    /// `0-2` and `3`; `None` pins nothing.
    pub cores: Option<(String, String)>,
    /// Fail when a ratio is below the target, not only below its floor.
    pub require_target: bool,
}

/// Runs the comparison and judges it against `bench/compare.toml`. A floor
/// that is missed is confirmed with as many rounds again before it fails.
///
/// # Errors
///
/// Fails if a side cannot start, a player cannot play or a file is missing.
pub async fn compare(
    root: &std::path::Path,
    options: &Options,
) -> Result<(Comparison, Verdict), BenchError> {
    if let Some((_, players)) = &options.cores {
        setup::pin_players(players)?;
    }
    let floors = Floors::load(&root.join("bench/compare.toml"))?;
    let orewyn = server_binary(root, Build::Shipped)?;
    let work = root.join("target/orewyn-bench/compare");
    let mut comparison = Comparison::new(options);
    let mut rounds = options.rounds.max(1);
    let mut done = 0;
    loop {
        while done < rounds {
            done += 1;
            phases::round(root, options, &orewyn, &work, done, &mut comparison).await?;
        }
        let verdict = floors.judge(&comparison, options.require_target);
        if verdict.below_floor.is_empty() || rounds > options.rounds.max(1) {
            let out = root.join("target/orewyn-bench/reports/compare.json");
            comparison.write_json(&out)?;
            return Ok((comparison, verdict));
        }
        rounds *= 2;
    }
}
