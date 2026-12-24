//! The material rule framework: vanilla's `MaterialRule`, `RuleEvaluator`,
//! `MaterialCondition` and `ConditionEvaluator`. A rule compiles against the context into
//! an evaluator that answers, for a solid block, which block goes there (or none).
//!
//! The conditions of the surface step are in `conditions`, the bandlands rule in
//! `bandlands`, and `Loader` reads rules and conditions from the JSON of the vanilla data.

mod bandlands;
mod cells;
pub mod conditions;
mod context;
mod env;
mod load;
mod ore_vein;
mod ore_vein_json;
mod rules;

pub use context::{LazyXz, LazyY, MaterialContext};
pub use env::{BiomeLookup, SurfaceEnv, SurfaceLookup};
#[cfg(test)]
mod tests;

pub use bandlands::BandlandsRule;
pub(crate) use load::block;
pub use load::{Loader, RuleHook};
pub use ore_vein::OreVeinRule;
pub use rules::{BlockRule, ConditionRule, SequenceRule};

#[cfg(test)]
mod surface_tests;

use crate::vanilla::worldgen::terrain::Block;

/// Answers for one position, with the context saying where it is.
pub trait RuleEvaluator {
    /// The block for the solid cell at `(x, y, z)`, or `None` to leave it to the next rule.
    fn try_apply(&mut self, ctx: &MaterialContext, x: i32, y: i32, z: i32) -> Option<Block>;

    /// Whether the rule gives no block anywhere in the chunk, so that it can be left out.
    fn never(&self) -> bool {
        false
    }
}

/// A condition on the context position.
pub trait ConditionEvaluator {
    /// Whether the condition holds at the context position.
    fn test(&mut self, ctx: &MaterialContext) -> bool;

    /// The answer, when it is the same everywhere in the chunk. A rule then compiles
    /// without the condition.
    fn constant(&self) -> Option<bool> {
        None
    }
}

/// A rule that compiles into an evaluator.
pub trait MaterialRule: Send + Sync {
    /// Compiles against the chunk's context.
    fn compile(&self, ctx: &mut MaterialContext) -> Box<dyn RuleEvaluator>;
}

/// A condition that compiles into an evaluator.
pub trait MaterialCondition: Send + Sync {
    /// Compiles against the chunk's context.
    fn compile(&self, ctx: &mut MaterialContext) -> Box<dyn ConditionEvaluator>;
}
