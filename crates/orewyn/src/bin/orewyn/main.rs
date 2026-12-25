//! The orewyn binary: reads the config, runs one instance, and shuts down
//! gracefully on SIGINT or SIGTERM.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod alloc_stats;
mod cluster_certs;
mod console;
mod proxy;
mod service;
mod signals;

use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{Context as _, bail};
use orewyn::config::{Cluster, Config, LogLevel, LogSettings};

mod convert_cli;
mod import_cli;
mod offline_cli;
mod restore_cli;

use alloc_stats::alloc_stats;
use orewyn::instance::{CrashReporter, Instance};

const DEFAULT_CONFIG: &str = "orewyn.toml";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut words = std::env::args().skip(1);
    match words.next().as_deref() {
        Some("certs") => return cluster_certs::run(words),
        Some("import") => return import_cli::run(words),
        _ => {}
    }
    if std::env::args().nth(1).as_deref() == Some("convert") {
        start_log(&LogSettings::default(), &BTreeMap::new());
        return convert_cli::run(std::env::args().skip(2));
    }
    let args = parse_args()?;
    let (mut config, created, path) = load_config(args.config.clone())?;
    // The tools that run beside an instance leave its log files alone.
    if args.upgrade.is_some()
        || args.restore.is_some()
        || args.check_plugins
        || args.replay.is_some()
    {
        config.log.dir = None;
    }
    start_log(&config.log, &config.plugins.log_levels);
    if let Some(from) = config.upgraded_from {
        tracing::warn!(
            file.path = %path.display(),
            minecraft.config.version = from,
            "the config file is of an older version and was upgraded in memory; add `config-version = {}`",
            orewyn::config::CONFIG_VERSION
        );
    }
    if created {
        tracing::info!(file.path = %path.display(), "created a config file with the defaults");
    }
    if let Some(world) = &args.upgrade {
        return upgrade(&config, world);
    }
    if let Some(name) = &args.restore {
        return restore_cli::run(&config, name);
    }
    if args.check_plugins {
        return offline_cli::check_plugins(&config);
    }
    if let Some(file) = &args.replay {
        return offline_cli::replay(&config, file, args.full);
    }
    if let Some(path) = &args.record {
        config.replay.record = true;
        config.replay.path.clone_from(path);
    }
    run(&config, &args)
        .await
        // The files say why the instance stopped, too.
        .inspect_err(
            |e| tracing::error!(exception.message = %format_args!("{e:#}"), "the instance failed"),
        )
}

/// Runs the instance, the proxy or the service instance until it is told to stop.
async fn run(config: &Config, args: &Args) -> anyhow::Result<()> {
    let signals = signals::Signals::catch()?;
    if matches!(config.cluster, Cluster::Proxy { .. }) {
        return proxy::run(config, signals).await;
    }
    if matches!(config.cluster, Cluster::Service { .. }) {
        return service::run(config, signals).await;
    }
    orewyn::instance::metrics::set_alloc_stats(alloc_stats);
    let crashes = CrashReporter::new(config);
    crashes.install();
    let instance = Instance::start(config).await?;
    crashes.watch(&instance);
    let mut dead = crashes.guard(&instance).context("starting the watchdog")?;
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
            Ok(()) = &mut dead => {
                // No shutdown: it would wait for the thread that is stuck.
                console.close();
                std::process::exit(1);
            }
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
    restore: Option<String>,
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
        restore: None,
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
            "restore" => {
                out.restore = Some(args.next().context("restore needs the name of a backup")?);
            }
            "--world" if upgrade => {
                out.upgrade = Some(args.next().context("--world needs a world ID")?);
            }
            _ => bail!(
                "usage: orewyn [--config <file>] [--check-plugins] [--metrics-out <file>] [--record <file>]\n       orewyn replay <file> [--config <file>] [--full]\n       orewyn upgrade [--config <file>] --world <id>\n       orewyn restore <backup> [--config <file>]\n       orewyn import <vanilla server folder> [--config <file>]"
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
        minecraft.world.id = world,
        minecraft.world.chunk.count = done.chunks,
        minecraft.world.chunk.upgraded = done.upgraded,
        "the world is upgraded"
    );
    Ok(())
}

/// Secrets never reach the log, and player addresses only on request.
fn start_log(settings: &LogSettings, plugins: &BTreeMap<String, LogLevel>) {
    orewyn::instance::logging::init(settings, plugins, console::Output);
}

/// Reads the named file, or `orewyn.toml`. A missing file is created with
/// the defaults, which the flag says.
fn load_config(path: Option<PathBuf>) -> anyhow::Result<(Config, bool, PathBuf)> {
    let path = path.unwrap_or_else(|| PathBuf::from(DEFAULT_CONFIG));
    let (config, created) =
        Config::load_or_create(&path).with_context(|| format!("loading {}", path.display()))?;
    Ok((config, created, path))
}
