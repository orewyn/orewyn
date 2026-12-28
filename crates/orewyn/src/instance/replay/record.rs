//! What an instance writes into the header of a recording.

use std::collections::BTreeMap;
use std::io::BufWriter;

use crate::config::Config;
use crate::instance::crash::private_file;
use crate::kernel::replay::{Header, RecordingRequest};
use crate::model::{GameMode, hash_bytes};
use anyhow::Context as _;

/// A digest of each part of the config that a tick's output depends on.
/// Paths and ports do not count: a replay runs elsewhere.
#[must_use]
pub fn config_digests(config: &Config) -> BTreeMap<String, u64> {
    let mut plugins = config.plugins.clone();
    plugins.dir = std::path::PathBuf::new();
    // The counts of threads do not change any output, so they are not part of the digest.
    let regions = crate::config::RegionSettings {
        workers: 0,
        generation_threads: 0,
        share_small_phases: false,
        ..config.regions
    };
    // The deadlines are wall-clock time and the shared cache only saves work, so they decide no
    // output that a replay can repeat.
    let limits = crate::config::PluginLimits {
        hard_deadline: std::time::Duration::ZERO,
        hang_deadline: std::time::Duration::ZERO,
        job_deadline: std::time::Duration::ZERO,
        shared_cache_mib: 0,
        ..config.plugin_limits
    };
    let mut worlds = config.worlds.clone();
    for w in &mut worlds.worlds {
        w.path = String::new();
    }
    let parts = [
        ("max-players", format!("{:?}", config.max_players)),
        ("worlds", format!("{worlds:?}")),
        ("plugins", format!("{plugins:?}")),
        ("plugin-limits", format!("{limits:?}")),
        ("events", format!("{:?}", config.events)),
        ("regions", format!("{regions:?}")),
    ];
    parts
        .into_iter()
        .map(|(name, text)| (name.to_owned(), hash_bytes(text.as_bytes())))
        .collect()
}

/// The header for this instance, without the package digests.
#[must_use]
pub fn header(config: &Config) -> Header {
    Header {
        orewyn: env!("CARGO_PKG_VERSION").to_owned(),
        protocol: crate::version::PROTOCOL_VERSION,
        tick_ms: config
            .tick_length
            .as_millis()
            .try_into()
            .unwrap_or(u64::MAX),
        config: config_digests(config),
        packages: BTreeMap::new(),
        full: config.replay.full_outputs,
        seeds: BTreeMap::new(),
        default_game_mode: None,
    }
}

/// The recording that the config asks for, if any.
///
/// # Errors
///
/// The file cannot be created.
pub fn request(config: &Config) -> anyhow::Result<Option<RecordingRequest>> {
    if !config.replay.record {
        return Ok(None);
    }
    let path = &config.replay.path;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    // An earlier recording is removed, not truncated, which would keep its mode.
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file()) {
        std::fs::remove_file(path).with_context(|| format!("removing {}", path.display()))?;
    }
    let file = private_file(path).with_context(|| format!("creating {}", path.display()))?;
    tracing::info!(file.path = %path.display(), "recording ticks for a replay");
    Ok(Some(RecordingRequest {
        sink: Box::new(BufWriter::new(file)),
        header: header(config),
    }))
}

/// Puts what the instance took from its worlds into the header of a recording: the seeds
/// of the chunk worlds and the saved default game mode.
pub(crate) fn with_saved(
    mut recording: RecordingRequest,
    seeds: &BTreeMap<String, i64>,
    default_game_mode: Option<GameMode>,
) -> RecordingRequest {
    recording.header.seeds.clone_from(seeds);
    recording.header.default_game_mode = default_game_mode;
    recording
}
