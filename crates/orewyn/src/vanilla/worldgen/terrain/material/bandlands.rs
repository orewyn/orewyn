//! `bandlands`: the terracotta bands of the badlands.

use super::{MaterialContext, MaterialRule, RuleEvaluator};
use crate::vanilla::worldgen::terrain::Block;

/// `bandlands`.
pub struct BandlandsRule;

impl MaterialRule for BandlandsRule {
    fn compile(&self, _ctx: &mut MaterialContext) -> Box<dyn RuleEvaluator> {
        Box::new(Eval)
    }
}

struct Eval;

impl RuleEvaluator for Eval {
    fn try_apply(&mut self, ctx: &MaterialContext, x: i32, y: i32, z: i32) -> Option<Block> {
        ctx.env().map(|env| env.system.band(x, y, z))
    }
}
