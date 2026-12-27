//! Jigsaw blocks, as their screens and block entities hold them.

use orewyn_shared::world::Compound;

/// The settings of a jigsaw block: its block entity.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct JigsawSettings {
    /// The name that other jigsaws look for.
    pub name: String,
    /// The name it looks for in the jigsaws of the pool.
    pub target: String,
    /// The template pool it draws from.
    pub pool: String,
    /// The block state that it turns into.
    pub final_state: String,
    /// `rollable` or `aligned`.
    pub joint: String,
    /// The order in which its child is expanded.
    pub placement_priority: i32,
    /// The order in which it is tried.
    pub selection_priority: i32,
}

/// The settings of a new jigsaw block, as vanilla's.
impl Default for JigsawSettings {
    fn default() -> Self {
        let empty = "minecraft:empty".to_owned();
        Self {
            name: empty.clone(),
            target: empty.clone(),
            pool: empty,
            final_state: "minecraft:air".to_owned(),
            joint: "rollable".to_owned(),
            placement_priority: 0,
            selection_priority: 0,
        }
    }
}

/// Writes and reads the block entities of jigsaw blocks.
pub trait JigsawBlockFormat {
    /// The block entity of a jigsaw block.
    fn jigsaw_block(&self, settings: &JigsawSettings) -> Vec<u8>;

    /// The settings that the block entity `nbt` of a jigsaw block holds.
    fn read_jigsaw_block(&self, nbt: &[u8]) -> JigsawSettings;

    /// A block entity that generated pieces filled.
    fn generated_block_entity(&self, data: &Compound) -> Vec<u8>;
}

/// What a jigsaw block's screen sends.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum JigsawScreen {
    /// Done: what the screen holds.
    Set {
        /// The block.
        pos: [i32; 3],
        /// What it holds.
        settings: JigsawSettings,
    },
    /// The Generate button.
    Generate {
        /// The block.
        pos: [i32; 3],
        /// The most pieces deep.
        levels: i32,
        /// Whether the jigsaws of the pieces stay.
        keep_jigsaws: bool,
    },
}
