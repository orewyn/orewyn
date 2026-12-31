//! One row of `states`.

use orewyn_shared::world::behaviour::{PushReaction, Pushing, Sound, Vary};
use serde::Deserialize;
use serde_json::Value;

/// Hardness, tool need, whether lava lights it, the blast resistance and the two map
/// colours of one state.
pub type Row = (f32, bool, bool, Option<f32>, [u8; 2]);
/// Where a row of the report has the blast resistance.
const BLAST: usize = 8;
/// Where a row has the map colour, then the one that a column of fluid under it takes.
const MAP: usize = 9;

/// What one row of `states` says.
#[derive(Deserialize)]
#[serde(from = "Value")]
pub(super) struct StateRow {
    pub(super) row: Row,
    pub(super) pushing: Pushing,
    /// The place sound.
    pub(super) place: Option<Sound>,
    /// Whether the row is long enough to have the map colours.
    pub(super) mapped: bool,
}

impl From<Value> for StateRow {
    fn from(v: Value) -> Self {
        let row = row(&v);
        Self {
            pushing: Pushing {
                reaction: PushReaction::parse(v[6].as_str().unwrap_or_default()),
                fixed: row.0 < 0.0,
                block_entity: v[7] == 1,
            },
            place: place(&v),
            mapped: v.as_array().map_or(0, Vec::len) > MAP + 1,
            row,
        }
    }
}

fn row(v: &Value) -> Row {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "vanilla's hardness is a float"
    )]
    let hardness = v[0].as_f64().unwrap_or(-1.0) as f32;
    let blast = v[BLAST].as_f64();
    #[allow(
        clippy::cast_possible_truncation,
        reason = "vanilla's resistance is a float"
    )]
    let blast = blast.filter(|b| *b >= 0.0).map(|b| b as f32);
    let color = |at: usize| {
        v[at]
            .as_u64()
            .and_then(|c| u8::try_from(c).ok())
            .unwrap_or(0)
    };
    let colors = [color(MAP), color(MAP + 1)];
    (hardness, v[1] == 1, v[2] == 1, blast, colors)
}

/// A state's row: `[hardness, tool, lava, sound, volume, pitch]`.
fn place(row: &Value) -> Option<Sound> {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "vanilla's volumes and pitches are floats"
    )]
    let number = |v: &Value| v.as_f64().unwrap_or(1.0) as f32;
    Some(Sound {
        id: row[3].as_u64().and_then(|v| u32::try_from(v).ok())?,
        volume: f32::midpoint(number(&row[4]), 1.0),
        pitch: number(&row[5]) * 0.8,
        vary: Vary::No,
    })
}
