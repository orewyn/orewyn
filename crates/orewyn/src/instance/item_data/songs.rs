//! The songs that the `jukebox_playable` component names.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Context;
use serde_json::Value;

use super::json;
use crate::model::item::Song;

/// The songs by name.
pub(super) struct Songs(BTreeMap<String, Song>);

impl Songs {
    /// Reads the registry that clients are sent, in its order, and the data of each song.
    pub(super) fn load(version: &Path) -> anyhow::Result<Self> {
        let network = json(&version.join("network.json"))?;
        let names = network["registries"]["minecraft:jukebox_song"]
            .as_array()
            .context("network.json has no `minecraft:jukebox_song` registry")?;
        let songs = (0..).zip(names).map(|(id, name)| {
            let name = name.as_str().context("a song has no name")?;
            let short = name.split_once(':').map_or(name, |n| n.1);
            let file = version.join(format!("data/minecraft/jukebox_song/{short}.json"));
            let song = json(&file)?;
            let seconds = song.get("length_in_seconds").and_then(Value::as_f64);
            let seconds = seconds.with_context(|| format!("{name} has no length"))?;
            let output = song.get("comparator_output").and_then(Value::as_u64);
            let output = output.with_context(|| format!("{name} has no output"))?;
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a few minutes"
            )]
            // Vanilla plays one second longer than the song.
            let ticks = (seconds * 20.0).ceil() as u32 + 20;
            let output = u8::try_from(output)?;
            Ok((name.to_owned(), Song { id, ticks, output }))
        });
        Ok(Self(songs.collect::<anyhow::Result<_>>()?))
    }

    /// The song of an item with these components.
    pub(super) fn of(&self, components: &Value) -> Option<Song> {
        let name = components.get("minecraft:jukebox_playable")?.as_str()?;
        self.0.get(name).copied()
    }
}
