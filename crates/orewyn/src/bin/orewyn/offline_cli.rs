//! `replay` and `--check-plugins`: the commands that open no port.

use anyhow::Context as _;
use orewyn::config::Config;
use orewyn::instance::{Instance, logging};

/// The most bytes of a recording that is replayed; it is held in memory.
const MAX_RECORDING: u64 = 1 << 30;

/// Runs a recording again with no network and says whether every tick matched.
/// Exits with status 1 when a tick differs and 2 when this is not the recorded run.
#[allow(
    clippy::print_stdout,
    reason = "the result is the output of this command"
)]
pub(crate) fn replay(config: &Config, file: &std::path::Path, full: bool) -> anyhow::Result<()> {
    let bytes = orewyn::storage::read_within(file, MAX_RECORDING)
        .with_context(|| format!("reading {}", file.display()))?;
    let recorded = orewyn::kernel::replay::read(&bytes)?;
    let replayed = orewyn::instance::replay::run(config, &recorded, Vec::new(), full);
    // The result comes after the log of the run.
    logging::flush();
    match replayed {
        Ok(outcome) => match outcome.divergence {
            None => {
                println!(
                    "replayed {} ticks: every output digest matches",
                    outcome.ticks
                );
                Ok(())
            }
            Some(d) => {
                println!("{d}");
                std::process::exit(1)
            }
        },
        Err(e @ orewyn::instance::replay::ReplayRunError::Differs(_)) => {
            println!("{e}");
            std::process::exit(2)
        }
        Err(e) => Err(e.into()),
    }
}

/// Prints the conflict report and exits with status 0 when there are no
/// errors. Binds no port.
#[allow(
    clippy::print_stdout,
    reason = "the report is the output of this command"
)]
pub(crate) fn check_plugins(config: &Config) -> anyhow::Result<()> {
    let report = Instance::check_plugins(config, Vec::new())?;
    logging::flush();
    if report.errors.is_empty() && report.warnings.is_empty() {
        println!("the plugins start without conflicts");
    } else {
        print!("{report}");
    }
    if report.errors.is_empty() {
        Ok(())
    } else {
        std::process::exit(1)
    }
}

/// Fills the plugin cache of `config`.
#[allow(
    clippy::print_stdout,
    reason = "the report is the output of this command"
)]
pub(crate) fn compile(config: &Config) -> anyhow::Result<()> {
    let packages = orewyn::instance::compile_plugins(config)?;
    logging::flush();
    println!("{packages} plugin packages are in the cache");
    Ok(())
}
