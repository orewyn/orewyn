//! The reports and tags that the rules read.

use super::weather::Climate;
use crate::vanilla::worldgen::biome::BiomeTemperature;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::vanilla::blocks::families::ByState;
use crate::vanilla::blocks::families::fluid::Holds;
use crate::vanilla::blocks::sounds::Sounds;
use crate::vanilla::light::LightProps;
use crate::vanilla::physics::{Shapes, state_shapes};
use crate::vanilla::worldgen::features::{StateRegistry, Tags, flag};
use orewyn_shared::world::behaviour::{PushReaction, Pushing, Traits};
use serde_json::Value;

mod row;
use row::{BLAST, Row, row};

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
    Reports(#[from] crate::vanilla::worldgen::data::DataError),
}

/// Everything `vanilla:blocks` reads.
pub struct Data {
    pub(crate) states: StateRegistry,
    pub(crate) blocks: Tags,
    pub(crate) fluids: Tags,
    rows: Vec<Row>,
    /// How a piston meets each state.
    pub(crate) pushing: Vec<Pushing>,
    /// The collision boxes, which fluids flow past.
    pub(crate) shapes: Shapes,
    /// Which fluids each state holds.
    pub(crate) holds: Holds,
    /// The odds of each block that fire can catch: `(catch, burn)`.
    pub(crate) flammable: BTreeMap<String, (u32, u32)>,
    /// The blocks that fire burns on for ever, by dimension type: a tag name.
    pub(crate) infiniburn: BTreeMap<String, String>,
    /// The names of the biomes in which fire burns out faster.
    pub(crate) humid_biomes: BTreeSet<String>,
    /// By biome ID, whether it is one of them; set by `VanillaBlocks::with_biomes`.
    pub(crate) humid: Vec<bool>,
    /// The climate of each biome, by name.
    pub(crate) biome_climates: BTreeMap<String, Climate>,
    /// The same by biome ID; set by `VanillaBlocks::with_biomes`.
    pub(crate) climates: Vec<Option<Climate>>,
    /// The items that a water cauldron takes the dye off.
    pub(crate) washable: BTreeSet<String>,
    /// The blocks that each item places: the standing block, then its wall form.
    pub(crate) items: BTreeMap<String, Vec<String>>,
    pub(crate) air: u32,
    pub(crate) light: LightProps,
    pub(crate) sounds: Sounds,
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
        let columns = doc["states"][0].as_array().map_or(0, Vec::len);
        if columns <= BLAST {
            return Err(bad(
                "no blast resistance; run `cargo xtask extract-data` again",
            ));
        }
        if rows.len() != states.len() {
            return Err(bad("the state count differs from `blocks.json`"));
        }
        let pushing = doc["states"]
            .as_array()
            .into_iter()
            .flatten()
            .zip(&rows)
            .map(|(v, row)| Pushing {
                reaction: PushReaction::parse(v[6].as_str().unwrap_or_default()),
                fixed: row.0 < 0.0,
                block_entity: v[7] == 1,
            })
            .collect();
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
        let path = vanilla_dir.join("reports/collision.json");
        let shapes = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| state_shapes(&text).map_err(|e| e.to_string()))
            .map_err(|reason| LoadError::File { path, reason })?;
        let blocks = Tags::load(vanilla_dir, "block");
        Ok(Self {
            washable: washable(vanilla_dir),
            light,
            families: ByState::new(&states),
            holds: Holds::new(&states, &blocks),
            shapes,
            states,
            blocks,
            fluids: Tags::load(vanilla_dir, "fluid"),
            rows,
            pushing,
            flammable: flammable(&doc).ok_or_else(|| bad("no `flammable`"))?,
            infiniburn: infiniburn(vanilla_dir),
            humid_biomes: humid_biomes(vanilla_dir),
            humid: Vec::new(),
            biome_climates: biome_climates(vanilla_dir),
            climates: Vec::new(),
            items,
            sounds: Sounds::new(&doc).ok_or_else(|| bad("no sounds"))?,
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

    /// Whether lava can set fire beside a block of this state.
    pub(crate) fn lava_lights(&self, state: u32) -> bool {
        self.rows.get(state as usize).is_some_and(|r| r.2)
    }

    /// What a state takes from an explosion's ray; `None` for air.
    pub(crate) fn blast_resistance(&self, state: u32) -> Option<f32> {
        self.rows.get(state as usize)?.3
    }

    pub(crate) fn traits(&self, state: u32) -> Traits {
        let at = state as usize;
        let Some((hardness, needs_tool, ..)) = self.rows.get(at).copied() else {
            return Traits {
                hardness: -1.0,
                needs_tool: false,
                full_cube: false,
                blocks_motion: false,
                fluid: false,
                leaves: false,
                replaceable: false,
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
            replaceable: s.has(state, flag::REPLACEABLE),
        }
    }
}

/// The items of the tag `cauldron_can_remove_dye`.
fn washable(vanilla_dir: &Path) -> BTreeSet<String> {
    let tags = Tags::load(vanilla_dir, "item");
    let members = tags.members("minecraft:cauldron_can_remove_dye");
    members.into_iter().map(str::to_owned).collect()
}

fn flammable(doc: &Value) -> Option<BTreeMap<String, (u32, u32)>> {
    let odds = |v: &Value| u32::try_from(v.as_u64().unwrap_or(0)).unwrap_or(0);
    let rows = doc["flammable"].as_object()?;
    Some(
        rows.iter()
            .map(|(name, v)| (name.clone(), (odds(&v[0]), odds(&v[1]))))
            .collect(),
    )
}

fn biome_climates(vanilla_dir: &Path) -> BTreeMap<String, Climate> {
    json_files(&vanilla_dir.join("data/minecraft/worldgen/biome"))
        .filter_map(|(id, doc)| {
            let climate = Climate {
                temperature: BiomeTemperature::from_json(&doc).ok()?,
                has_precipitation: doc["has_precipitation"] == true,
            };
            Some((id, climate))
        })
        .collect()
}

fn humid_biomes(vanilla_dir: &Path) -> BTreeSet<String> {
    json_files(&vanilla_dir.join("data/minecraft/worldgen/biome"))
        .filter(|(_, doc)| doc["attributes"]["minecraft:gameplay/increased_fire_burnout"] == true)
        .map(|(id, _)| id)
        .collect()
}

/// The documents of a folder of vanilla data, by ID.
fn json_files(dir: &Path) -> impl Iterator<Item = (String, Value)> {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten();
    files.filter_map(|file| {
        let id = file.path().file_stem()?.to_str()?.to_owned();
        let doc = serde_json::from_slice(&std::fs::read(file.path()).ok()?).ok()?;
        Some((format!("minecraft:{id}"), doc))
    })
}

/// The `infiniburn` tag of each vanilla dimension type, without its namespace.
fn infiniburn(vanilla_dir: &Path) -> BTreeMap<String, String> {
    json_files(&vanilla_dir.join("data/minecraft/dimension_type"))
        .filter_map(|(id, doc)| {
            let tag = doc["infiniburn"].as_str()?.strip_prefix("#minecraft:")?;
            Some((id, tag.to_owned()))
        })
        .collect()
}

fn names(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| n.as_str().map(str::to_owned))
        .collect()
}
