//! Merging the status decisions of plugins.

use loam_model::{StatusDecision, check_png_64x64};
use loam_plugin::PluginId;

/// Longest MOTD, in characters.
const MAX_MOTD_CHARS: usize = 2048;
/// Most lines in the sample.
const MAX_SAMPLE: usize = 24;
/// Longest sample line, in characters.
const MAX_SAMPLE_CHARS: usize = 96;
/// Largest icon, in bytes. The status JSON has a size limit.
const MAX_FAVICON: usize = 12 * 1024;

/// The fields that a plugin declared, as in its manifest.
pub struct Declared<'a>(pub &'a [String]);

impl Declared<'_> {
    fn has(&self, field: &str) -> bool {
        self.0.iter().any(|f| f == field)
    }
}

/// Puts the fields that `from` sets and declared into `into`. A field that
/// the plugin did not declare, or that is not valid, is dropped with a log
/// line: the status response never fails because of a plugin.
pub fn merge(
    into: &mut StatusDecision,
    from: StatusDecision,
    declared: &Declared<'_>,
    plugin: &PluginId,
) {
    let take = |name: &str, present: bool| -> bool {
        if !present {
            return false;
        }
        if declared.has(name) {
            return true;
        }
        tracing::warn!(%plugin, field = name, "the plugin set a field its manifest does not declare; ignored");
        false
    };
    if take("motd", from.motd.is_some()) {
        into.motd = from.motd.filter(|t| {
            let ok = t.to_plain().chars().count() <= MAX_MOTD_CHARS;
            if !ok {
                tracing::warn!(%plugin, "the motd is over {MAX_MOTD_CHARS} characters; ignored");
            }
            ok
        });
    }
    if take("version-name", from.version_name.is_some()) {
        into.version_name = from.version_name;
    }
    if take("protocol", from.protocol.is_some()) {
        into.protocol = from.protocol;
    }
    if take("online", from.online.is_some()) {
        into.online = from.online;
    }
    if take("max", from.max.is_some()) {
        into.max = from.max;
    }
    if take("sample", from.sample.is_some()) {
        into.sample = from.sample.map(|s| {
            s.into_iter()
                .take(MAX_SAMPLE)
                .map(|mut e| {
                    e.name = e.name.chars().take(MAX_SAMPLE_CHARS).collect();
                    e
                })
                .collect()
        });
    }
    if take("favicon", from.favicon.is_some()) {
        into.favicon = from.favicon.filter(|png| match check_png_64x64(png) {
            Ok(()) if png.len() <= MAX_FAVICON => true,
            Ok(()) => {
                tracing::warn!(%plugin, "the favicon is over {MAX_FAVICON} bytes; ignored");
                false
            }
            Err(e) => {
                tracing::warn!(%plugin, "the favicon {e}; ignored");
                false
            }
        });
    }
}
