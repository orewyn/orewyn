//! The Loam binary: reads the config, runs one instance, and shuts down
//! gracefully on SIGINT or SIGTERM.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod cluster_certs;

mod signals;

use std::path::PathBuf;

use anyhow::{Context as _, bail};
use loam_config::Config;

mod convert_cli;

use loam_server::Instance;
use tracing_subscriber::EnvFilter;

const DEFAULT_CONFIG: &str = "loam.toml";

/// The counting allocator ([ADR 0062](../../docs/adr/0062-metrics-feature-and-counting-allocator.md)).
#[cfg(feature = "metrics")]
#[global_allocator]
static ALLOC: &stats_alloc::StatsAlloc<std::alloc::System> = &stats_alloc::INSTRUMENTED_SYSTEM;

/// Allocations and allocated bytes so far.
#[cfg(feature = "metrics")]
fn alloc_stats() -> (u64, u64) {
    let s = ALLOC.stats();
    (s.allocations as u64, s.bytes_allocated as u64)
}

#[cfg(not(feature = "metrics"))]
const fn alloc_stats() -> (u64, u64) {
    (0, 0)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut words = std::env::args().skip(1);
    if words.next().is_some_and(|w| w == "certs") {
        return cluster_certs::run(words);
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    if std::env::args().nth(1).as_deref() == Some("convert") {
        return convert_cli::run(std::env::args().skip(2));
    }
    let args = parse_args()?;
    let mut config = load_config(args.config.clone())?;
    if let Some(world) = &args.upgrade {
        return upgrade(&config, world);
    }
    if args.check_plugins {
        return check_plugins(&config);
    }
    if let Some(file) = &args.replay {
        return replay(&config, file, args.full);
    }
    if let Some(path) = &args.record {
        config.replay.record = true;
        config.replay.path.clone_from(path);
    }
    let signals = signals::Signals::catch()?;
    let instance = Instance::start(&config).await?;
    let metrics_stop = tokio_util::sync::CancellationToken::new();
    let metrics = args
        .metrics_out
        .as_deref()
        .map(|path| {
            loam_server::metrics::spawn(
                path,
                instance.kernel_stats(),
                alloc_stats,
                metrics_stop.clone(),
            )
        })
        .transpose()
        .context("opening the metrics file")?;
    let mut lines = read_stdin();
    let stats = instance.kernel_stats();
    let signal = signals.wait();
    tokio::pin!(signal);
    loop {
        tokio::select! {
            r = &mut signal => break r?,
            () = stats.stop_requested() => break,
            Some(line) = lines.recv() => instance.command(&line),
        }
    }
    // The last line counts the run, not the shutdown.
    metrics_stop.cancel();
    if let Some(m) = metrics {
        let _ = m.await;
    }
    instance.shutdown().await;
    Ok(())
}

struct Args {
    config: Option<PathBuf>,
    check_plugins: bool,
    metrics_out: Option<PathBuf>,
    record: Option<PathBuf>,
    replay: Option<PathBuf>,
    full: bool,
    upgrade: Option<String>,
}

/// `--config <file>`, `--check-plugins` and `--metrics-out <file>`.
fn parse_args() -> anyhow::Result<Args> {
    let mut args = std::env::args().skip(1);
    let mut out = Args {
        config: None,
        check_plugins: false,
        metrics_out: None,
        record: None,
        replay: None,
        full: false,
        upgrade: None,
    };
    let mut upgrade = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--config" => {
                out.config = Some(PathBuf::from(args.next().context("--config needs a file")?));
            }
            "--check-plugins" => out.check_plugins = true,
            "--metrics-out" => {
                out.metrics_out = Some(PathBuf::from(
                    args.next().context("--metrics-out needs a file")?,
                ));
            }
            "--record" => {
                out.record = Some(PathBuf::from(args.next().context("--record needs a file")?));
            }
            "replay" => {
                out.replay = Some(PathBuf::from(args.next().context("replay needs a file")?));
            }
            "--full" => out.full = true,
            "upgrade" => upgrade = true,
            "--world" if upgrade => {
                out.upgrade = Some(args.next().context("--world needs a world ID")?);
            }
            _ => bail!(
                "usage: loam-server [--config <file>] [--check-plugins] [--metrics-out <file>] [--record <file>]\n       loam-server replay <file> [--config <file>] [--full]\n       loam-server upgrade [--config <file>] --world <id>"
            ),
        }
    }
    if upgrade && out.upgrade.is_none() {
        bail!("upgrade needs --world <id>");
    }
    Ok(out)
}

/// The lines of standard input, each a command at operator level 4. A
/// thread reads them, so that shutdown never waits for a line.
fn read_stdin() -> tokio::sync::mpsc::Receiver<String> {
    let (tx, rx) = tokio::sync::mpsc::channel(16);
    std::thread::spawn(move || {
        for line in std::io::stdin().lines() {
            let Ok(line) = line else { break };
            if !line.trim().is_empty() && tx.blocking_send(line.trim().to_owned()).is_err() {
                break;
            }
        }
    });
    rx
}

/// Upgrades every chunk of a world of an older version, with progress in the log.
fn upgrade(config: &Config, world: &str) -> anyhow::Result<()> {
    let done = loam_server::upgrade_world(config, world)?;
    tracing::info!(
        world,
        chunks = done.chunks,
        upgraded = done.upgraded,
        "the world is upgraded"
    );
    Ok(())
}

/// Runs a recording again with no network and says whether every tick matched.
/// Exits with status 1 when a tick differs and 2 when this is not the recorded run.
#[allow(
    clippy::print_stdout,
    reason = "the result is the output of this command"
)]
fn replay(config: &Config, file: &std::path::Path, full: bool) -> anyhow::Result<()> {
    let bytes = std::fs::read(file).with_context(|| format!("reading {}", file.display()))?;
    let recorded = loam_kernel::replay::read(&bytes)?;
    match loam_server::replay::run(config, &recorded, Vec::new(), full) {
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
        Err(e @ loam_server::replay::ReplayRunError::Differs(_)) => {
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
fn check_plugins(config: &Config) -> anyhow::Result<()> {
    let report = Instance::check_plugins(config, Vec::new())?;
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

/// Reads the named file, or `loam.toml`. A missing file is created with
/// the defaults.
fn load_config(path: Option<PathBuf>) -> anyhow::Result<Config> {
    let path = path.unwrap_or_else(|| PathBuf::from(DEFAULT_CONFIG));
    let (config, created) =
        Config::load_or_create(&path).with_context(|| format!("loading {}", path.display()))?;
    if created {
        tracing::info!(path = %path.display(), "created a config file with the defaults");
    }
    Ok(config)
}
