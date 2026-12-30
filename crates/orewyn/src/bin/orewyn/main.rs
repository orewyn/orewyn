//! The Orewyn binary: reads the config, runs one instance, and shuts down
//! gracefully on SIGINT or SIGTERM.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod alloc_stats;
mod arenas;
mod args;
mod cluster_certs;
mod console;
mod proxy;
mod service;
mod signals;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use orewyn::config::{Cluster, Config, LogLevel, LogSettings};

mod convert_cli;
mod import_cli;
mod offline_cli;
mod restore_cli;

use alloc_stats::alloc_stats;
use args::{Args, parse_args};
use orewyn::instance::otlp::Export;
use orewyn::instance::{CrashReporter, Instance};
use tracing::Instrument as _;

const DEFAULT_CONFIG: &str = "orewyn.toml";
/// Read from the working folder, where vanilla has it.
const SERVER_PROPERTIES: &str = "server.properties";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    arenas::cap();
    let mut words = std::env::args().skip(1);
    match words.next().as_deref() {
        Some("certs") => return cluster_certs::run(words),
        Some("import") => return import_cli::run(words),
        Some("convert") => {
            start_log(
                &LogSettings::default(),
                &BTreeMap::new(),
                &Export::default(),
            );
            return convert_cli::run(words);
        }
        _ => {}
    }
    let args = parse_args()?;
    let (mut config, created, path) = load_config(args.config.clone())?;
    // The tools that run beside an instance leave its log files alone.
    if args.upgrade.is_some()
        || args.restore.is_some()
        || args.check_plugins
        || args.compile
        || args.replay.is_some()
    {
        config.log.dir = None;
        (config.otlp.logs, config.otlp.traces) = (false, false);
    }
    let addresses = config.log.player_addresses;
    let export = Export::prepare(&config.otlp, &config.instance_name, addresses)?;
    start_log(&config.log, &config.plugins.log_levels, &export);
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
    orewyn::instance::warn_readable_secrets(&config);
    orewyn::instance::log_server_properties(&config);
    if let Some(world) = &args.upgrade {
        return upgrade(&config, world);
    }
    if let Some(name) = &args.restore {
        return restore_cli::run(&config, name);
    }
    if args.check_plugins {
        return offline_cli::check_plugins(&config);
    }
    if args.compile {
        return offline_cli::compile(&config);
    }
    if let Some(file) = &args.replay {
        return offline_cli::replay(&config, file, args.full);
    }
    if let Some(path) = &args.record {
        config.replay.record = true;
        config.replay.path.clone_from(path);
    }
    let ran = run(&config, &args, &export).await;
    if let Err(e) = &ran {
        // The files say why the instance stopped, too.
        tracing::error!(exception.message = %format_args!("{e:#}"), "the instance failed");
    }
    export.shutdown().await;
    ran
}

/// Runs the instance, the proxy or the service instance until it is told to stop.
async fn run(config: &Config, args: &Args, export: &Export) -> anyhow::Result<()> {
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
    let start = tracing::info_span!(parent: None, "minecraft.server.start");
    let instance = Instance::start(config).instrument(start).await?;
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
                instance.clock(),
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
                export.shutdown().await;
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
    let stop = tracing::info_span!(parent: None, "minecraft.server.stop");
    instance.shutdown().instrument(stop).await;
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
fn start_log(settings: &LogSettings, plugins: &BTreeMap<String, LogLevel>, export: &Export) {
    orewyn::instance::logging::init(settings, plugins, export, console::Output);
}

/// Reads the named file, or `orewyn.toml`. A missing file is created with
/// the defaults, which the flag says.
fn load_config(path: Option<PathBuf>) -> anyhow::Result<(Config, bool, PathBuf)> {
    let path = path.unwrap_or_else(|| PathBuf::from(DEFAULT_CONFIG));
    let (config, created) = Config::load_or_create_beside(&path, Path::new(SERVER_PROPERTIES))
        .with_context(|| format!("loading {}", path.display()))?;
    Ok((config, created, path))
}
