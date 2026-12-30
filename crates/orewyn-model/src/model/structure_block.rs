//! Structure blocks, as their screens and block entities hold them.

use super::StructureEntity;
use orewyn_shared::world::behaviour::{StructureMirror, StructureRotation};
use orewyn_shared::world::{
    BlockRegistry, SavedBoat, SavedCart, SavedEntity, SavedFall, SavedPlaced,
};

/// An entity of a structure, as the list of a chunk that holds its kind has it.
#[derive(Debug, Clone, PartialEq)]
pub enum StructureThing {
    /// An armour stand, item frame or painting.
    Placed(SavedPlaced),
    /// A minecart.
    Cart(SavedCart),
    /// A boat or raft.
    Boat(SavedBoat),
    /// A falling block or primed TNT.
    Fall(SavedFall),
    /// A mob, a loose item or orb, or an entity of a plugin or a command, with its riders.
    Entity(Box<SavedEntity>),
}

impl StructureThing {
    /// Where it is saved.
    #[must_use]
    pub fn position(&self) -> [f64; 3] {
        match self {
            Self::Placed(e) => e.position.into(),
            Self::Cart(e) => e.position.into(),
            Self::Boat(e) => e.position.into(),
            Self::Fall(e) => e.position.into(),
            Self::Entity(e) => e.position.into(),
        }
    }

    /// The block that it is in: the one that it occupies, for one that hangs.
    #[must_use]
    pub fn block(&self) -> [i32; 3] {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        let floor = self.position().map(|v| v.floor() as i32);
        match self {
            Self::Placed(e) => e.hangs().map_or(floor, |(block, _)| block.into()),
            _ => floor,
        }
    }

    /// Moves it, and those that ride it, by `to`. The block that one hangs on stays.
    pub fn moved(&mut self, to: impl Fn([f64; 3]) -> [f64; 3]) {
        match self {
            Self::Placed(e) => e.position = to(e.position.into()).into(),
            Self::Cart(e) => e.position = to(e.position.into()).into(),
            Self::Boat(e) => e.position = to(e.position.into()).into(),
            Self::Fall(e) => e.position = to(e.position.into()).into(),
            Self::Entity(e) => each_rider(e, &mut |e| e.position = to(e.position.into()).into()),
        }
    }
}

/// Does `change` to an entity and to those that ride it.
pub fn each_rider(entity: &mut SavedEntity, change: &mut impl FnMut(&mut SavedEntity)) {
    change(entity);
    for rider in &mut entity.passengers {
        each_rider(rider, change);
    }
}

/// What a structure block does, vanilla's `StructureMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum StructureMode {
    /// Saves the box that it shows.
    Save,
    /// Places a structure.
    Load,
    /// Marks a corner for a save block of the same name.
    Corner,
    /// Marks data inside a structure.
    #[default]
    Data,
}

impl StructureMode {
    /// Every mode, in vanilla's order.
    pub const ALL: [Self; 4] = [Self::Save, Self::Load, Self::Corner, Self::Data];

    /// The name in the block state.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Save => "save",
            Self::Load => "load",
            Self::Corner => "corner",
            Self::Data => "data",
        }
    }
}

/// A button of a structure block's screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StructureButton {
    /// Done.
    Done,
    /// Save.
    Save,
    /// Load.
    Load,
    /// Detect the size from the corner blocks.
    Detect,
}

/// The settings of a structure block: its block entity.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a switch of vanilla's block entity"
)]
pub struct StructureSettings {
    /// What it does.
    pub mode: StructureMode,
    /// The structure's ID, or empty.
    pub name: String,
    /// Who saved it.
    pub author: String,
    /// The text of a data block.
    pub metadata: String,
    /// Where the box starts, from the block.
    pub offset: [i32; 3],
    /// The size of the box.
    pub size: [i32; 3],
    /// The flip of a load.
    pub mirror: StructureMirror,
    /// The turn of a load.
    pub rotation: StructureRotation,
    /// The share of the blocks that a load places.
    pub integrity: f32,
    /// The seed of that choice; 0 draws one.
    pub seed: i64,
    /// Whether entities are left out.
    pub ignore_entities: bool,
    /// Whether a load leaves the shapes of the blocks as saved.
    pub strict: bool,
    /// Whether a redstone signal reaches it.
    pub powered: bool,
    /// Whether the client draws the air of the box.
    pub show_air: bool,
    /// Whether the client draws the box.
    pub show_bounding_box: bool,
}

/// The settings of a new structure block.
impl Default for StructureSettings {
    fn default() -> Self {
        Self {
            mode: StructureMode::default(),
            name: String::new(),
            author: String::new(),
            metadata: String::new(),
            offset: [0, 1, 0],
            size: [0; 3],
            mirror: StructureMirror::None,
            rotation: StructureRotation::None,
            integrity: 1.0,
            seed: 0,
            ignore_entities: true,
            strict: false,
            powered: false,
            show_air: false,
            show_bounding_box: true,
        }
    }
}

/// An entity as a plugin gives it, in the form of a schematic.
#[derive(Debug, Clone, PartialEq)]
pub struct SchematicEntity {
    /// Where it is, from the schematic's origin.
    pub pos: [f64; 3],
    /// Its type.
    pub id: String,
    /// Its data without `id` and `Pos`, as network NBT.
    pub data: Vec<u8>,
}

/// Writes and reads the block entities of structure blocks.
pub trait StructureBlockFormat {
    /// The block entity of a structure block.
    fn structure_block(&self, settings: &StructureSettings) -> Vec<u8>;

    /// The settings that the block entity `nbt` of a structure block holds.
    fn read_structure_block(&self, nbt: &[u8]) -> StructureSettings;

    /// The entity that the network NBT `nbt` holds; `None` if it cannot be read. A
    /// minecart is read without its riders.
    fn read_entity(&self, nbt: &[u8], blocks: &BlockRegistry) -> Option<StructureThing>;

    /// The entity of a plugin's schematic as a structure lists it, and how many entities it
    /// is with its riders. What only Orewyn keeps beside vanilla's data (the owner, its
    /// components and values) is taken out. `None` if its data cannot be read or its riders
    /// are stacked more than [`MAX_RIDER_DEPTH`] deep. `mark` is noted on it and its riders.
    fn schematic_entity(
        &self,
        entity: &SchematicEntity,
        mark: Option<&str>,
    ) -> Option<(StructureEntity, usize)>;

    /// Whether [`Self::schematic_entity`] noted `mark` on the entity of the network NBT `nbt`.
    fn marked(&self, nbt: &[u8], mark: &str) -> bool;

    /// The network NBT of `thing` as it is now.
    fn write_entity(&self, thing: &StructureThing, blocks: &BlockRegistry) -> Option<Vec<u8>>;
}

/// How many riders a placed entity of a plugin may stack on each other.
pub const MAX_RIDER_DEPTH: usize = 4;

/// Whether `part` of an ID can name a file without leaving its folder.
#[must_use]
pub fn plain_id_part(part: &str) -> bool {
    !part.is_empty()
        && !part.starts_with('.')
        && part.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.')
        })
}

/// The structure ID that was typed, with its namespace. `None` where it is no ID.
#[must_use]
pub fn structure_id(typed: &str) -> Option<String> {
    let (namespace, path) = typed.split_once(':').unwrap_or(("minecraft", typed));
    let valid =
        typed.len() <= 256 && plain_id_part(namespace) && path.split('/').all(plain_id_part);
    valid.then(|| format!("{namespace}:{path}"))
}

/// What a structure block's screen sends.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StructureSubmit {
    /// The block.
    pub pos: [i32; 3],
    /// The button.
    pub button: StructureButton,
    /// What the screen holds; it has no author and no power.
    pub settings: StructureSettings,
}
