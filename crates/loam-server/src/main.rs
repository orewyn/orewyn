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
    let config = load_config(args.config)?;
    if args.check_plugins {
        return check_plugins(&config);
    }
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
    wait_for_signal().await?;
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
}

/// `--config <file>`, `--check-plugins` and `--metrics-out <file>`.
fn parse_args() -> anyhow::Result<Args> {
    let mut args = std::env::args().skip(1);
    let mut out = Args {
        config: None,
        check_plugins: false,
        metrics_out: None,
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
            _ => bail!(
                "usage: loam-server [--config <file>] [--check-plugins] [--metrics-out <file>]"
            ),
        }
    }
    Ok(out)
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

#[cfg(unix)]
async fn wait_for_signal() -> anyhow::Result<()> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate())?;
    tokio::select! {
        r = tokio::signal::ctrl_c() => r?,
        _ = term.recv() => {}
    }
    Ok(())
}

#[cfg(not(unix))]
async fn wait_for_signal() -> anyhow::Result<()> {
    tokio::signal::ctrl_c().await?;
    Ok(())
}
