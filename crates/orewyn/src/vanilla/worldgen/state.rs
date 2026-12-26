//! `RandomState`: the seed, and the noises made from it.

use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::noise::{NormalNoise, Normalization};

/// `VerticalAnchor.Context`: the height range that vertical anchors resolve against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchors {
    /// The lowest block Y.
    pub min_y: i32,
    /// The number of blocks from the lowest Y up.
    pub height: i32,
    /// The sea level.
    pub sea_level: i32,
}

#[cfg(test)]
impl Anchors {
    /// The overworld: Y -64 to 319, sea level 63.
    pub(crate) const OVERWORLD: Self = Self {
        min_y: -64,
        height: 384,
        sea_level: 63,
    };
}

/// Reads `NormalNoise.Parameters` from a noise JSON file.
pub(crate) fn noise_parameters(
    json: &serde_json::Value,
    id: &str,
) -> Result<NormalNoise, DataError> {
    let number = |key: &str, default: f64| {
        json.get(key)
            .map_or(Some(default), serde_json::Value::as_f64)
    };
    let bad = |what: &str| DataError::invalid(format!("noise {id}: bad {what}"));
    let base_amplitude = number("base_amplitude", 1.0).ok_or_else(|| bad("base_amplitude"))?;
    let base_octave = json
        .get("base_octave")
        .and_then(serde_json::Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(|| bad("base_octave"))?;
    let octave_count = json
        .get("octave_count")
        .map_or(Some(1), serde_json::Value::as_u64);
    let octave_count = usize::try_from(octave_count.ok_or_else(|| bad("octave_count"))?)
        .map_err(|_| bad("octave_count"))?;
    let normalization = match json.get("normalize") {
        None | Some(serde_json::Value::Bool(true)) => Normalization::Enabled,
        Some(serde_json::Value::Bool(false)) => Normalization::Disabled,
        Some(serde_json::Value::String(s)) if s == "legacy" => Normalization::Legacy,
        Some(_) => return Err(bad("normalize")),
    };
    let modifiers: Vec<f64> = match json.get("amplitude_modifiers") {
        None => Vec::new(),
        Some(v) => v
            .as_array()
            .and_then(|a| a.iter().map(serde_json::Value::as_f64).collect())
            .ok_or_else(|| bad("amplitude_modifiers"))?,
    };
    Ok(NormalNoise::new(
        base_amplitude,
        base_octave,
        octave_count,
        normalization,
        &modifiers,
    ))
}
