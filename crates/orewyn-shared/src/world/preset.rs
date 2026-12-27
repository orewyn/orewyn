//! A vanilla world preset of the overworld: what the `overworld` generator makes.

use crate::world::prelude::*;

/// The biome of a flat or single biome world that names none.
pub const DEFAULT_BIOME: &str = "minecraft:plains";

/// The most blocks that the layers of a flat world fill: the height of the overworld.
pub const MAX_FLAT_HEIGHT: u32 = 384;

/// One vanilla world preset (`level-type`), with its settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Preset {
    /// `minecraft:normal`.
    #[default]
    Normal,
    /// `minecraft:large_biomes`: biomes four times as wide.
    LargeBiomes,
    /// `minecraft:amplified`: much higher terrain.
    Amplified,
    /// `minecraft:single_biome_surface`: normal terrain with one biome everywhere.
    SingleBiome(String),
    /// `minecraft:flat`: the same layers everywhere.
    Flat(Box<Flat>),
}

/// `FlatLevelGeneratorSettings`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Flat {
    /// The layers, from the bottom of the world up.
    pub layers: Vec<FlatLayer>,
    /// The biome of every column.
    pub biome: String,
    /// Whether the features of the biome are placed (trees, grass, ores).
    pub features: bool,
    /// Whether lava lakes are placed.
    pub lakes: bool,
    /// The structure sets that can start. `None` allows every one.
    pub structure_sets: Option<Vec<String>>,
}

/// One layer of a flat world.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct FlatLayer {
    /// The block, `namespace:name`, in its default state.
    pub block: String,
    /// How many blocks high it is.
    pub height: u32,
}

impl Default for Flat {
    /// Vanilla's `minecraft:flat` preset: bedrock, dirt and grass in the plains, with
    /// strongholds and villages.
    fn default() -> Self {
        let layer = |block: &str, height| FlatLayer {
            block: block.to_string(),
            height,
        };
        Self {
            layers: Vec::from([
                layer("minecraft:bedrock", 1),
                layer("minecraft:dirt", 2),
                layer("minecraft:grass_block", 1),
            ]),
            biome: DEFAULT_BIOME.to_string(),
            features: false,
            lakes: false,
            structure_sets: Some(Vec::from([
                "minecraft:strongholds".to_string(),
                "minecraft:villages".to_string(),
            ])),
        }
    }
}

impl Flat {
    /// The blocks that all layers fill.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.layers
            .iter()
            .fold(0, |sum, l| sum.saturating_add(l.height))
    }
}
