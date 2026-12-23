//! The reports and tags that the rules read.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::blocks::families::ByState;
use crate::light::LightProps;
use crate::worldgen::features::{StateRegistry, Tags, flag};
use orewyn_world::behaviour::Traits;
use serde_json::Value;

/// Why the data could not be read.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// A file is missing or has another shape.
    #[error("{path}: {reason}; run `cargo xtask extract-data`")]
    File {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        reason: String,
    },
    /// The block reports cannot be read.
    #[error("{0}; run `cargo xtask extract-data`")]
    Reports(#[from] crate::worldgen::data::DataError),
}

/// Hardness and tool need of one state.
type Row = (f32, bool);

/// Everything `vanilla:blocks` reads.
pub struct Data {
    pub(crate) states: StateRegistry,
    pub(crate) blocks: Tags,
    pub(crate) fluids: Tags,
    rows: Vec<Row>,
    /// The blocks that each item places: the standing block, then its wall form.
    pub(crate) items: BTreeMap<String, Vec<String>>,
    pub(crate) air: u32,
    light: LightProps,
    /// The family of each state.
    pub(crate) families: ByState,
}

impl Data {
    /// Reads `data/vanilla/<version>`.
    ///
    /// # Errors
    ///
    /// Fails if a report is missing or has another shape.
    pub fn load(vanilla_dir: &Path) -> Result<Self, LoadError> {
        let states = StateRegistry::load(vanilla_dir)?;
        let path = vanilla_dir.join("reports/behaviour.json");
        let bad = |reason: &str| LoadError::File {
            path: path.clone(),
            reason: reason.to_owned(),
        };
        let text = std::fs::read_to_string(&path).map_err(|e| bad(&e.to_string()))?;
        let doc: Value = serde_json::from_str(&text).map_err(|e| bad(&e.to_string()))?;
        let rows: Vec<Row> = doc["states"]
            .as_array()
            .ok_or_else(|| bad("no `states`"))?
            .iter()
            .map(row)
            .collect();
        if rows.len() != states.len() {
            return Err(bad("the state count differs from `blocks.json`"));
        }
        let items = doc["items"]
            .as_object()
            .ok_or_else(|| bad("no `items`"))?
            .iter()
            .map(|(item, blocks)| (item.clone(), names(blocks)))
            .collect();
        let air = states
            .default_state("minecraft:air")
            .ok_or_else(|| bad("no air"))?;
        let light_path = vanilla_dir.join("reports/light.json");
        let light = std::fs::read_to_string(&light_path)
            .map_err(|e| e.to_string())
            .and_then(|text| LightProps::from_report(&text))
            .map_err(|reason| LoadError::File {
                path: light_path,
                reason,
            })?;
        Ok(Self {
            light,
            families: ByState::new(&states),
            states,
            blocks: Tags::load(vanilla_dir, "block"),
            fluids: Tags::load(vanilla_dir, "fluid"),
            rows,
            items,
            air,
        })
    }

    /// Whether light gets from a block of `above` into the top of a block of `below`: their
    /// faces leave a gap and `above` does not take all of it.
    pub(crate) fn lets_light_in(&self, below: u32, above: u32) -> bool {
        const UP: usize = 1;
        let lower = self.light.get(self.light.class(below));
        let upper = self.light.get(self.light.class(above));
        !lower.occludes(upper, UP) && upper.dampening < 15
    }

    pub(crate) fn traits(&self, state: u32) -> Traits {
        let at = state as usize;
        let Some((hardness, needs_tool)) = self.rows.get(at).copied() else {
            return Traits {
                hardness: -1.0,
                needs_tool: false,
                full_cube: false,
                blocks_motion: false,
                fluid: false,
                leaves: false,
            };
        };
        let s = &self.states;
        // `blocksMotion` is the legacy solid flag, but for cobweb and bamboo saplings.
        let name = s.name(state);
        let blocks_motion = s.has(state, flag::SOLID)
            && name != "minecraft:cobweb"
            && name != "minecraft:bamboo_sapling";
        Traits {
            hardness,
            needs_tool,
            full_cube: s.has(state, flag::FULL_COLLISION),
            blocks_motion,
            fluid: s.has(state, flag::FLUID),
            leaves: s.is_class(state, "LeavesBlock"),
        }
    }
}

fn row(v: &Value) -> Row {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "vanilla's hardness is a float"
    )]
    let hardness = v[0].as_f64().unwrap_or(-1.0) as f32;
    (hardness, v[1] == 1)
}

fn names(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| n.as_str().map(str::to_owned))
        .collect()
}
