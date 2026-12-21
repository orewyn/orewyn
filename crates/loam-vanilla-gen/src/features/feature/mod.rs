//! Configured features: the type, its parsed config and `place`.

mod ore;
mod select;
mod simple;
pub(crate) mod tree;

use serde_json::Value;

use super::library::Library;
use super::provider::{bad, type_of};
use super::region::Region;
use crate::data::DataError;
use crate::random::WorldgenRandom;

/// What a feature places with: the region, the random source and the library.
pub struct Ctx<'a> {
    /// The blocks.
    pub region: &'a mut Region,
    /// The decoration random source.
    pub random: &'a mut WorldgenRandom,
    /// The data.
    pub lib: &'a Library,
}

/// A `ConfiguredFeature`.
pub enum Feature {
    /// `ore`.
    Ore(ore::Ore),
    /// `scattered_ore`.
    ScatteredOre(ore::Ore),
    /// `simple_block`.
    SimpleBlock(simple::SimpleBlock),
    /// `random_selector`, `simple_random_selector`, `random_boolean_selector`, `sequence`,
    /// `overlay`.
    Select(select::Select),
    /// `tree`.
    Tree(Box<tree::Tree>),
    /// `fallen_tree`.
    FallenTree(Box<tree::Fallen>),
    /// A type that is not implemented yet: it places nothing.
    Unsupported(String),
}

impl Feature {
    /// Reads a configured feature.
    ///
    /// # Errors
    /// For a malformed config.
    pub fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let ty = type_of(v);
        Ok(match ty {
            "ore" => Self::Ore(ore::Ore::parse(lib, v)?),
            "scattered_ore" => Self::ScatteredOre(ore::Ore::parse(lib, v)?),
            "simple_block" => Self::SimpleBlock(simple::SimpleBlock::parse(lib, v)?),
            "random_selector"
            | "simple_random_selector"
            | "random_boolean_selector"
            | "sequence"
            | "overlay" => Self::Select(select::Select::parse(lib, ty, v)?),
            "fallen_tree" => Self::FallenTree(Box::new(tree::Fallen::parse(lib, v)?)),
            "tree" => Self::Tree(Box::new(tree::Tree::parse(lib, v)?)),
            "" => return Err(bad("feature without a type")),
            other => {
                lib.note_unsupported(other);
                Self::Unsupported(other.to_owned())
            }
        })
    }

    /// `place(level, generator, random, origin)`.
    pub fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        match self {
            Self::Ore(o) => o.place(ctx, origin),
            Self::ScatteredOre(o) => o.place_scattered(ctx, origin),
            Self::SimpleBlock(s) => s.place(ctx, origin),
            Self::Select(s) => s.place(ctx, origin),
            Self::Tree(t) => t.place(ctx, origin),
            Self::FallenTree(t) => t.place(ctx, origin),
            Self::Unsupported(_) => false,
        }
    }
}
