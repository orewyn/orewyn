//! The behaviour report, as far as the rules read it.

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::{PushReaction, Pushing, Sound};
use serde::Deserialize;
use serde_json::Value;

use crate::vanilla::blocks::sounds;

/// The keys that the rules read. The others are skipped and every state is turned into a
/// [`StateRow`] as it is read, so no tree of the file is built
/// ([ADR-0186](../../../../../../docs/adr/ADR-0186-tables-are-shared-and-chunks-are-packed.md)).
#[derive(Deserialize)]
pub(super) struct Report {
    pub(super) states: Vec<StateRow>,
    pub(super) flammable: BTreeMap<String, Value>,
    pub(super) items: BTreeMap<String, Value>,
    pub(super) toggles: BTreeMap<String, Value>,
    #[serde(rename = "use")]
    pub(super) used: BTreeMap<String, Value>,
}

/// Hardness, tool need, whether lava lights it, the blast resistance and the two map
/// colours of one state.
pub(super) type Row = (f32, bool, bool, Option<f32>, [u8; 2]);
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
            place: sounds::place(&v),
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
