//! How a structure or a block is flipped and turned.

use alloc::sync::Arc;

use super::BlockView;
use crate::world::Compound;
use crate::world::prelude::*;

/// A turn around the vertical axis, vanilla's `Rotation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "report", derive(serde::Serialize, serde::Deserialize))]
pub enum StructureRotation {
    /// Not turned.
    #[default]
    None,
    /// A quarter turn clockwise.
    Clockwise90,
    /// A half turn.
    Half,
    /// A quarter turn counterclockwise.
    Counterclockwise90,
}

impl StructureRotation {
    /// Every turn, in vanilla's order.
    pub const ALL: [Self; 4] = [
        Self::None,
        Self::Clockwise90,
        Self::Half,
        Self::Counterclockwise90,
    ];

    /// This turn followed by `next`.
    #[must_use]
    pub const fn then(self, next: Self) -> Self {
        Self::ALL[(self as usize + next as usize) % 4]
    }

    /// The width, height and depth of a box of `size` that is turned.
    #[must_use]
    pub const fn size(self, [x, y, z]: [i32; 3]) -> [i32; 3] {
        match self {
            Self::None | Self::Half => [x, y, z],
            Self::Clockwise90 | Self::Counterclockwise90 => [z, y, x],
        }
    }

    /// The name in the block entity of a test instance block.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Clockwise90 => "clockwise_90",
            Self::Half => "180",
            Self::Counterclockwise90 => "counterclockwise_90",
        }
    }

    /// The position turned about the origin.
    #[must_use]
    pub const fn apply(self, [x, y, z]: [i32; 3]) -> [i32; 3] {
        match self {
            Self::None => [x, y, z],
            Self::Clockwise90 => [-z, y, x],
            Self::Half => [-x, y, -z],
            Self::Counterclockwise90 => [z, y, -x],
        }
    }
}

/// The flip that comes before the turn, vanilla's `Mirror`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "report", derive(serde::Serialize, serde::Deserialize))]
pub enum StructureMirror {
    /// Not flipped.
    #[default]
    None,
    /// North and south swap.
    LeftRight,
    /// West and east swap.
    FrontBack,
}

impl StructureMirror {
    /// Every flip, in vanilla's order.
    pub const ALL: [Self; 3] = [Self::None, Self::LeftRight, Self::FrontBack];

    /// The position flipped about the origin.
    #[must_use]
    pub const fn apply(self, [x, y, z]: [i32; 3]) -> [i32; 3] {
        match self {
            Self::None => [x, y, z],
            Self::LeftRight => [x, y, -z],
            Self::FrontBack => [-x, y, z],
        }
    }
}

/// What a provider knows of placing its blocks from a structure.
pub trait Stamps {
    /// The state flipped and then turned.
    fn turned(&self, state: u32, _mirror: StructureMirror, _rotation: StructureRotation) -> u32 {
        state
    }

    /// Which of the `count` blocks of a structure, in its order, a load of this `integrity`
    /// places, as vanilla's `BlockRotProcessor` draws them from `seed`.
    fn kept(&self, count: usize, _integrity: f32, _seed: i64) -> Vec<bool> {
        vec![true; count]
    }

    /// The pieces that a jigsaw block generates, as vanilla's `JigsawPlacement`. `None` is where
    /// the provider grows none.
    fn jigsaw(&self, _view: &dyn BlockView, _start: &JigsawStart<'_>) -> Option<Built> {
        None
    }

    /// The blocks that the configured feature `name` (`namespace:path`) places at `at`, as
    /// `/place feature` does. `None` is where it places nothing.
    ///
    /// # Errors
    ///
    /// There is no such feature, or the provider places none.
    fn feature(
        &self,
        _view: &dyn BlockView,
        _name: &str,
        _at: [i32; 3],
        _seed: i64,
    ) -> Result<Option<Built>, String> {
        Err("the blocks of this world place no features".into())
    }
}

/// The files of the world's data packs and saved structures, which win over the vanilla data.
pub trait DataPacks: core::fmt::Debug + Send + Sync {
    /// The JSON of `id` in the folder `kind` of its namespace, such as `structure` or
    /// `worldgen/template_pool`, or why it cannot be read. `None` where no pack has it.
    fn read(&self, kind: &str, id: &str) -> Option<Result<String, String>>;
}

/// What a press of a jigsaw block's Generate button asks for.
#[derive(Debug, Clone, Copy)]
pub struct JigsawStart<'a> {
    /// Where the first piece's jigsaw goes: in front of the jigsaw block.
    pub at: [i32; 3],
    /// The template pool, with its namespace.
    pub pool: &'a str,
    /// The name of the jigsaw of the first piece that goes there.
    pub target: &'a str,
    /// The most pieces deep.
    pub levels: i32,
    /// Whether the jigsaws of the pieces stay.
    pub keep_jigsaws: bool,
    /// The world's seed.
    pub seed: i64,
    /// The data packs of the world, if a folder keeps it.
    pub packs: Option<&'a Arc<dyn DataPacks>>,
}

/// The blocks of generated pieces or of a placed feature.
#[derive(Debug, Default)]
pub struct Built {
    /// The blocks, full ones first.
    pub blocks: Vec<([i32; 3], u32)>,
    /// The data of their block entities.
    pub block_entities: Vec<([i32; 3], Compound)>,
    /// The entities: the block of each and its saved data, under vanilla's keys and
    /// without a UUID.
    pub entities: Vec<([i32; 3], Compound)>,
    /// Whether a block fell where no chunk is loaded, and so is not among `blocks`.
    pub unloaded: bool,
}
