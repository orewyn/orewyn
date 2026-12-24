//! The orewyn binary: reads the config, runs one instance, and shuts down
//! gracefully on SIGINT or SIGTERM.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod alloc_stats;
mod cluster_certs;
mod console;
mod proxy;
mod signals;

use std::path::PathBuf;

use anyhow::{Context as _, bail};
use orewyn::config::{Cluster, Config};

mod convert_cli;

use alloc_stats::alloc_stats;
use orewyn::instance::{CrashReporter, Instance, redact::Redacted};
use tracing_subscriber::EnvFilter;

const DEFAULT_CONFIG: &str = "orewyn.toml";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut words = std::env::args().skip(1);
    if words.next().is_some_and(|w| w == "certs") {
        return cluster_certs::run(words);
    }
    tracing_subscriber::fmt()
        // Secrets and player addresses never reach the log.
        .with_writer(Redacted(console::Output))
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
    if matches!(config.cluster, Cluster::Proxy { .. }) {
        return proxy::run(&config, signals).await;
    }
    orewyn::instance::metrics::set_alloc_stats(alloc_stats);
    let crashes = CrashReporter::new(&config);
    crashes.install();
    let instance = Instance::start(&config).await?;
    crashes.watch(&instance);
    let metrics_stop = tokio_util::sync::CancellationToken::new();
    let metrics = args
        .metrics_out
        .as_deref()
        .map(|path| {
            orewyn::instance::metrics::spawn(
                path,
                instance.kernel_stats(),
                alloc_stats,
                metrics_stop.clone(),
            )
        })
        .transpose()
        .context("opening the metrics file")?;
    let mut console = console::start(instance.completer());
    let stats = instance.kernel_stats();
    let signal = signals.wait();
    tokio::pin!(signal);
    loop {
        tokio::select! {
            r = &mut signal => break r?,
            () = stats.stop_requested() => break,
            Some(typed) = console.typed() => match typed {
                console::Typed::Line(line) => instance.command(&line),
                console::Typed::Stop => break,
            },
        }
    }
    // The terminal is as it was before the shutdown says anything.
    console.close();
    // The last line counts the run, not the shutdown.
    metrics_stop.cancel();
    if let Some(m) = metrics {
        let _ = m.await;
    }
    instance.shutdown().await;
    all_saved(&stats)
}

/// A stop that lost data does not end as if all was well.
fn all_saved(stats: &orewyn::kernel::KernelStats) -> anyhow::Result<()> {
    let unsaved = stats.saves().unsaved();
    if unsaved.is_empty() {
        Ok(())
    } else {
        bail!(
            "the instance stopped, but did not save {}",
            unsaved.join(", ")
        )
    }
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
                "usage: orewyn [--config <file>] [--check-plugins] [--metrics-out <file>] [--record <file>]\n       orewyn replay <file> [--config <file>] [--full]\n       orewyn upgrade [--config <file>] --world <id>"
            ),
        }
    }
    if upgrade && out.upgrade.is_none() {
        bail!("upgrade needs --world <id>");
    }
    Ok(out)
}

/// Upgrades every chunk of a world of an older version, with progress in the log.
fn upgrade(config: &Config, world: &str) -> anyhow::Result<()> {
    let done = orewyn::instance::upgrade_world(config, world)?;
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
    let recorded = orewyn::kernel::replay::read(&bytes)?;
    match orewyn::instance::replay::run(config, &recorded, Vec::new(), full) {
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

/// Reads the named file, or `orewyn.toml`. A missing file is created with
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
