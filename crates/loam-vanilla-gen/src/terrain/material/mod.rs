//! The material rule framework: vanilla's `MaterialRule`, `RuleEvaluator`,
//! `MaterialCondition` and `ConditionEvaluator`. A rule compiles against the context into
//! an evaluator that answers, for a solid block, which block goes there (or none).
//!
//! The individual conditions (biome, noise threshold, stone depth, water, steep, hole,
//! y above, vertical gradient, temperature, not, above preliminary surface) and the
//! bandlands rule belong to the surface step and implement these traits.

mod context;
mod env;
mod ore_vein;
mod rules;

pub use context::{LazyXz, LazyY, MaterialContext};
pub use env::{BiomeLookup, SurfaceEnv, SurfaceLookup};
#[cfg(test)]
mod tests;

pub use ore_vein::OreVeinRule;
pub use rules::{BlockRule, ConditionRule, SequenceRule};

use crate::terrain::Block;

/// Answers for one position, with the context saying where it is.
pub trait RuleEvaluator {
    /// The block for the solid cell at `(x, y, z)`, or `None` to leave it to the next rule.
    fn try_apply(&mut self, ctx: &MaterialContext, x: i32, y: i32, z: i32) -> Option<Block>;
}

/// A condition on the context position.
pub trait ConditionEvaluator {
    /// Whether the condition holds at the context position.
    fn test(&mut self, ctx: &MaterialContext) -> bool;
}

/// A rule that compiles into an evaluator.
pub trait MaterialRule {
    /// Compiles against the chunk's context.
    fn compile(&self, ctx: &mut MaterialContext) -> Box<dyn RuleEvaluator>;
}

/// A condition that compiles into an evaluator.
pub trait MaterialCondition {
    /// Compiles against the chunk's context.
    fn compile(&self, ctx: &mut MaterialContext) -> Box<dyn ConditionEvaluator>;
}
