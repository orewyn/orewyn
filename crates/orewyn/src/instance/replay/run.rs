//! The headless run: the recorded inputs go through the kernel again, tick
//! by tick, and each tick's output digest is compared with the recording.

use crate::instance::world_providers::chunked;
use crate::kernel::replay::{Header, ReplayFile};
use crate::model::Fed;
use crate::plugin::host::{BootError, Headless, Host, NativePlugin, PathData, PipelineSettings};
use crate::{config::Config, instance::player_store};
use std::fmt;
use std::sync::Arc;

use super::record::config_digests;

/// The first tick whose outputs differ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Divergence {
    /// The tick.
    pub tick: u64,
    /// The recorded digest.
    pub recorded: u64,
    /// The digest of this run.
    pub replayed: u64,
    /// The recorded outputs, when the recording kept them.
    pub recorded_outputs: Option<Vec<String>>,
    /// The outputs of this run, when `full` was asked for.
    pub replayed_outputs: Option<Vec<String>>,
}

/// How a replay ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Ticks that were run.
    pub ticks: usize,
    /// The first tick that differs, if any.
    pub divergence: Option<Divergence>,
}

/// Why a replay did not run.
#[derive(Debug, thiserror::Error)]
pub enum ReplayRunError {
    /// The file or the plugins differ from the recording; each line names one difference.
    #[error("this run is not the recorded one:\n{}", .0.join("\n"))]
    Differs(Vec<String>),
    /// The plugins could not start.
    #[error(transparent)]
    Boot(#[from] BootError),
    /// A recorded reload set that the plugins refuse now.
    #[error("a recorded reload cannot be applied: {0}")]
    Reload(String),
    /// The vanilla data cannot be read.
    #[error("{0:#}")]
    Data(anyhow::Error),
    /// The access lists cannot be read.
    #[error("{0:#}")]
    Lists(anyhow::Error),
}

impl fmt::Display for Divergence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "tick {} differs: recorded digest {:016x}, replayed {:016x}",
            self.tick, self.recorded, self.replayed
        )?;
        if let (Some(a), Some(b)) = (&self.recorded_outputs, &self.replayed_outputs) {
            for line in a.iter().filter(|l| !b.contains(l)) {
                write!(f, "\n  recorded only: {line}")?;
            }
            for line in b.iter().filter(|l| !a.contains(l)) {
                write!(f, "\n  replayed only: {line}")?;
            }
        }
        Ok(())
    }
}

/// What differs between the recorded header and this run.
fn differences(
    header: &Header,
    config: &Config,
    packages: &std::collections::BTreeMap<String, u64>,
) -> Vec<String> {
    let mut out = Vec::new();
    if header.protocol != crate::version::PROTOCOL_VERSION {
        out.push(format!(
            "protocol version: recorded {}, this build {}",
            header.protocol,
            crate::version::PROTOCOL_VERSION
        ));
    }
    let now = config_digests(config);
    for (key, digest) in &header.config {
        if now.get(key) != Some(digest) {
            out.push(format!("config section `{key}` differs"));
        }
    }
    for (file, digest) in &header.packages {
        match packages.get(file) {
            None => out.push(format!("plugin file `{file}` is missing")),
            Some(d) if d != digest => out.push(format!("plugin file `{file}` differs")),
            Some(_) => {}
        }
    }
    for file in packages
        .keys()
        .filter(|f| !header.packages.contains_key(*f))
    {
        out.push(format!("plugin file `{file}` was not in the recording"));
    }
    out
}

/// The kernel of a replay: the plugins of the config and its chunk worlds, which write nothing.
fn start(
    config: &Config,
    file: &ReplayFile,
    natives: Vec<Box<dyn NativePlugin>>,
    full: bool,
) -> Result<Headless, ReplayRunError> {
    let (read, registry_data) =
        crate::instance::vanilla::read(config, &natives).map_err(ReplayRunError::Data)?;
    let providers = crate::instance::WorldProviders::default();
    let seeds = Some(&file.header.seeds);
    let chunked = chunked(config, &read, &providers, seeds, &crate::clock::SystemClock)
        .map_err(ReplayRunError::Data)?;
    let (registries, packs, content) = (read.registries, read.packs, read.content);
    let mut worlds = crate::instance::settings::with_spawns(
        crate::instance::settings::world_set(config),
        &chunked,
    );
    crate::instance::hardcore::mark(config, &mut worlds, crate::instance::hardcore::Save::Keep)
        .map_err(ReplayRunError::Data)?;
    let items =
        Arc::new(crate::instance::vanilla::items(&config.data_dir).map_err(ReplayRunError::Data)?);
    let physics = chunked.physics;
    let mut players = player_store::settings(config, physics, &items, None, &packs, &content)
        .map_err(ReplayRunError::Data)?;
    players.hardcore.clone_from(&worlds.hardcore);
    super::detached::stores(&mut players);
    super::detached::progress(config, &mut players, &registries, &content);
    let facts =
        crate::instance::facts::facts(&config.data_dir, &players.items, &registries, &content);
    let access = super::detached::access(config, &file.header).map_err(ReplayRunError::Lists)?;
    let headless = Host::headless(
        &config.plugins,
        config.plugin_limits,
        &worlds,
        natives,
        PipelineSettings {
            services: crate::plugin::host::HostServices::unanswered(
                config,
                Arc::clone(&packs),
                players.tests.clone(),
            ),
            // A replay writes no list and no time.
            commands: crate::kernel::CommandEnv {
                replaying: true,
                clocks: std::collections::BTreeMap::new(),
                // ponytail: a replay starts from the default rules, borders and weather.
                // Upgrade path: record them for each world in the header of the replay.
                rules: std::collections::BTreeMap::new(),
                borders: std::collections::BTreeMap::new(),
                weather: std::collections::BTreeMap::new(),
                // ponytail: nor chunk tickets and world values; the header could record them.
                tickets: std::collections::BTreeMap::new(),
                world_values: std::collections::BTreeMap::new(),
                pregeneration: None,
                backups: None,
                seeds: chunked.seeds,
                directory: crate::instance::directory::replayed(config),
                ..crate::instance::commands::env(config, Arc::new(access), &packs, &content.tags)
            },
            events: &config.events,
            regions: config.regions,
            reload: config.reload,
            config_path: None,
            server_properties: config.server_properties.clone(),
            recording: None,
            chunk_worlds: chunked.worlds,
            // A replay writes nothing, so an export fails in it.
            templates: crate::kernel::TemplateWorlds {
                exporter: None,
                ..chunked.templates
            },
            generators: chunked.generators.into_values().collect(),
            mobs: chunked.mobs,
            players,
            loot: Some(crate::instance::vanilla::loot(&config.data_dir, &content)),
            paths: Some(PathData::new(&config.data_dir, &chunked.blocks, &content)),
            facts: Some(facts),
            registry_data,
        },
        full,
    )?;
    Ok(headless)
}

/// Runs a recording again.
///
/// With `full` the outputs of each tick are kept, so that a differing tick
/// shows what differs when the recording kept them too.
///
/// # Errors
///
/// A plugin that cannot start, or a config or plugin package that is not the recorded one.
pub fn run(
    config: &Config,
    file: &ReplayFile,
    natives: Vec<Box<dyn NativePlugin>>,
    full: bool,
) -> Result<Outcome, ReplayRunError> {
    let mut headless = start(config, file, natives, full)?;
    let diff = differences(&file.header, config, &headless.packages);
    if !diff.is_empty() {
        return Err(ReplayRunError::Differs(diff));
    }
    let mut kept = Vec::new();
    for record in &file.ticks {
        for input in record.inputs.iter().flat_map(crate::model::Input::flat) {
            let fed = headless.link.feed(input.clone());
            // A dropped login answer would read as an edge that stopped waiting.
            if matches!(fed, Fed::Commands(_) | Fed::Login(_)) {
                kept.push(fed);
            }
        }
        headless.stepper.follow(record);
        for set in &record.reload {
            headless.reload(set).map_err(ReplayRunError::Reload)?;
        }
        let got = headless.stepper.step();
        super::detached::read_commands(&mut kept);
        let replayed = got.as_ref().map_or(0, |g| g.digest);
        if replayed != record.digest {
            return Ok(Outcome {
                ticks: usize::try_from(record.tick).unwrap_or(usize::MAX),
                divergence: Some(Divergence {
                    tick: record.tick,
                    recorded: record.digest,
                    replayed,
                    recorded_outputs: record.outputs.clone(),
                    replayed_outputs: got.and_then(|g| g.outputs),
                }),
            });
        }
    }
    Ok(Outcome {
        ticks: file.ticks.len(),
        divergence: None,
    })
}
