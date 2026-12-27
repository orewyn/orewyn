//! The instruments that the `instrument` component names.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Context;
use serde_json::Value;

use super::json;
use crate::model::item::Instrument;

/// Reads the registry that clients are sent, and the data of each instrument.
pub(super) fn load(version: &Path) -> anyhow::Result<BTreeMap<String, Instrument>> {
    let network = json(&version.join("network.json"))?;
    let names = network["registries"]["minecraft:instrument"]
        .as_array()
        .context("network.json has no `minecraft:instrument` registry")?;
    names
        .iter()
        .map(|name| {
            let name = name.as_str().context("an instrument has no name")?;
            let short = name.split_once(':').map_or(name, |n| n.1);
            let file = version.join(format!("data/minecraft/instrument/{short}.json"));
            let entry = json(&file)?;
            let sound = entry.get("sound_event").and_then(Value::as_str);
            let sound = sound.with_context(|| format!("{name} has no sound"))?;
            let seconds = entry.get("use_duration").and_then(Value::as_f64);
            let seconds = seconds.with_context(|| format!("{name} has no duration"))?;
            let range = entry.get("range").and_then(Value::as_f64);
            let range = range.with_context(|| format!("{name} has no range"))?;
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a few seconds and a few hundred blocks"
            )]
            let instrument = Instrument {
                sound: sound.to_owned(),
                ticks: (seconds * 20.0).floor() as u32,
                range: range as f32,
            };
            Ok((name.to_owned(), instrument))
        })
        .collect()
}
