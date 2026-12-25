//! What an instance writes into the header of a recording.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufWriter;

use crate::config::Config;
use crate::kernel::replay::{Header, RecordingRequest};
use crate::model::hash_bytes;
use anyhow::Context as _;

/// A digest of each part of the config that a tick's output depends on.
/// Paths and ports do not count: a replay runs elsewhere.
#[must_use]
pub fn config_digests(config: &Config) -> BTreeMap<String, u64> {
    let mut plugins = config.plugins.clone();
    plugins.dir = std::path::PathBuf::new();
    // The worker count does not change any output, so it is not part of the digest.
    let regions = crate::config::RegionSettings {
        workers: 0,
        ..config.regions
    };
    // The deadlines are wall-clock time, so they decide no output that a replay can repeat.
    let limits = crate::config::PluginLimits {
        hard_deadline: std::time::Duration::ZERO,
        job_deadline: std::time::Duration::ZERO,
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
        tick_ms: crate::instance::running::TICK
            .as_millis()
            .try_into()
            .unwrap_or(u64::MAX),
        config: config_digests(config),
        packages: BTreeMap::new(),
        full: config.replay.full_outputs,
        seeds: BTreeMap::new(),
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
    let file = File::create(path).with_context(|| format!("creating {}", path.display()))?;
    tracing::info!(file.path = %path.display(), "recording ticks for a replay");
    Ok(Some(RecordingRequest {
        sink: Box::new(BufWriter::new(file)),
        header: header(config),
    }))
}

/// Puts the seeds of the chunk worlds into the header of a recording.
pub(crate) fn with_seeds(
    recording: Option<RecordingRequest>,
    seeds: &BTreeMap<String, i64>,
) -> Option<RecordingRequest> {
    recording.map(|mut r| {
        r.header.seeds.clone_from(seeds);
        r
    })
}
