//! The Loam binary: reads the config, runs one instance, and shuts down
//! gracefully on SIGINT or SIGTERM.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::path::PathBuf;

use anyhow::{Context as _, bail};
use loam_config::Config;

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
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    let args = parse_args()?;
    let mut config = load_config(args.config.clone())?;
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
    let signals = Signals::catch()?;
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
    signals.wait().await?;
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
    };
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
            _ => bail!(
                "usage: loam-server [--config <file>] [--check-plugins] [--metrics-out <file>] [--record <file>]\n       loam-server replay <file> [--config <file>] [--full]"
            ),
        }
    }
    Ok(out)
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

/// The signals that stop the instance. They are caught from the moment this is made, so it is
/// made before the port opens: a signal right after that must still shut down gracefully.
#[cfg(unix)]
struct Signals {
    interrupt: tokio::signal::unix::Signal,
    terminate: tokio::signal::unix::Signal,
}

#[cfg(unix)]
impl Signals {
    fn catch() -> std::io::Result<Self> {
        use tokio::signal::unix::{SignalKind, signal};
        Ok(Self {
            interrupt: signal(SignalKind::interrupt())?,
            terminate: signal(SignalKind::terminate())?,
        })
    }

    async fn wait(mut self) -> anyhow::Result<()> {
        tokio::select! {
            _ = self.interrupt.recv() => {}
            _ = self.terminate.recv() => {}
        }
        Ok(())
    }
}

/// Elsewhere only Ctrl-C stops the instance.
#[cfg(not(unix))]
struct Signals;

#[cfg(not(unix))]
impl Signals {
    fn catch() -> std::io::Result<Self> {
        Ok(Self)
    }

    async fn wait(self) -> anyhow::Result<()> {
        tokio::signal::ctrl_c().await?;
        Ok(())
    }
}
