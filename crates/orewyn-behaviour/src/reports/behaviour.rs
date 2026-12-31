//! The tables of the report.

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::{Pushing, Sound};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::row::{Row, StateRow};

/// What the block rules read of the report.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct BehaviourTable {
    /// The row of each state.
    pub rows: Vec<Row>,
    /// How a piston meets each state.
    pub pushing: Vec<Pushing>,
    /// The place sound of each state.
    pub place: Vec<Option<Sound>>,
    /// The odds of each block that fire can catch: `(catch, burn)`.
    pub flammable: BTreeMap<String, (u32, u32)>,
    /// The blocks that each item places: the standing block, then its wall form.
    pub items: BTreeMap<String, Vec<String>>,
    /// Open (or on) and close (or off) sound and block ID, by block name.
    pub toggles: BTreeMap<String, [u32; 3]>,
    /// The sound of using an item, by item name, and the sounds of buckets, by their own.
    pub used: BTreeMap<String, u32>,
}

/// The keys that [`BehaviourTable`] reads. The others are skipped and every state is turned
/// into a [`StateRow`] as it is read, so no tree of the file is built
/// ([ADR-0186](../../../../docs/adr/ADR-0186-tables-are-shared-and-chunks-are-packed.md)).
#[derive(Deserialize)]
struct Report {
    states: Vec<StateRow>,
    flammable: BTreeMap<String, Value>,
    items: BTreeMap<String, Value>,
    toggles: BTreeMap<String, Value>,
    #[serde(rename = "use")]
    used: BTreeMap<String, Value>,
}

impl BehaviourTable {
    /// Reads `reports/behaviour.json`.
    ///
    /// # Errors
    ///
    /// Fails if the JSON has another shape, or is of an extraction without map colours.
    pub fn from_report(json: &str) -> Result<Self, String> {
        let report: Report = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if report.states.first().is_none_or(|s| !s.mapped) {
            return Err("no map colours; run `cargo xtask extract-data` again".to_owned());
        }
        let id = |v: &Value| v.as_u64().and_then(|v| u32::try_from(v).ok());
        let odds = |v: &Value| id(v).unwrap_or(0);
        let flammable = report.flammable.into_iter();
        let items = report.items.into_iter();
        let toggles = report.toggles.into_iter();
        let used = report.used.into_iter();
        Ok(Self {
            rows: report.states.iter().map(|s| s.row).collect(),
            pushing: report.states.iter().map(|s| s.pushing).collect(),
            place: report.states.iter().map(|s| s.place).collect(),
            flammable: flammable
                .map(|(name, v)| (name, (odds(&v[0]), odds(&v[1]))))
                .collect(),
            items: items.map(|(item, blocks)| (item, names(&blocks))).collect(),
            toggles: toggles
                .filter_map(|(n, v)| Some((n, [id(&v[0])?, id(&v[1])?, id(&v[2])?])))
                .collect(),
            used: used.filter_map(|(n, v)| Some((n, id(&v)?))).collect(),
        })
    }
}

fn names(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| n.as_str().map(str::to_owned))
        .collect()
}

/// The `picks` of the report, which the items take, apart from the rest so that they decode
/// no table of the rules.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct PickTable {
    /// `"block": [item, property...]`.
    pub rows: BTreeMap<String, Vec<String>>,
}

/// What [`PickTable`] reads: every other key is skipped, not kept.
#[derive(Deserialize)]
struct PickReport {
    picks: Option<BTreeMap<String, Vec<String>>>,
}

impl PickTable {
    /// Reads the `picks` of `reports/behaviour.json`.
    ///
    /// # Errors
    ///
    /// Fails if the JSON has another shape or has no `picks`.
    pub fn from_report(json: &str) -> Result<Self, String> {
        let report: PickReport = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let rows = report.picks.ok_or("it has no `picks`")?;
        Ok(Self { rows })
    }
}
