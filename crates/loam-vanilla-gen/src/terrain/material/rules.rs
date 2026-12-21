//! The generic rules: `block`, `sequence` and `condition`.

use super::{ConditionEvaluator, MaterialCondition, MaterialContext, MaterialRule, RuleEvaluator};
use crate::terrain::Block;

/// `block`: always this state.
pub struct BlockRule(pub Block);

impl MaterialRule for BlockRule {
    fn compile(&self, _ctx: &mut MaterialContext) -> Box<dyn RuleEvaluator> {
        Box::new(Always(self.0.clone()))
    }
}

struct Always(Block);

impl RuleEvaluator for Always {
    fn try_apply(&mut self, _: &MaterialContext, _: i32, _: i32, _: i32) -> Option<Block> {
        Some(self.0.clone())
    }
}

/// `sequence`: the first rule that gives a block.
pub struct SequenceRule(pub Vec<Box<dyn MaterialRule>>);

impl MaterialRule for SequenceRule {
    fn compile(&self, ctx: &mut MaterialContext) -> Box<dyn RuleEvaluator> {
        let rules: Vec<_> = self.0.iter().map(|r| r.compile(ctx)).collect();
        Box::new(Sequence(rules))
    }
}

struct Sequence(Vec<Box<dyn RuleEvaluator>>);

impl RuleEvaluator for Sequence {
    fn try_apply(&mut self, ctx: &MaterialContext, x: i32, y: i32, z: i32) -> Option<Block> {
        self.0.iter_mut().find_map(|r| r.try_apply(ctx, x, y, z))
    }
}

/// `condition`: the rule, when the condition holds.
pub struct ConditionRule {
    /// The condition (`if_true`).
    pub condition: Box<dyn MaterialCondition>,
    /// The rule (`then_run`).
    pub then_run: Box<dyn MaterialRule>,
}

impl MaterialRule for ConditionRule {
    fn compile(&self, ctx: &mut MaterialContext) -> Box<dyn RuleEvaluator> {
        Box::new(Conditional {
            condition: self.condition.compile(ctx),
            then_run: self.then_run.compile(ctx),
        })
    }
}

struct Conditional {
    condition: Box<dyn ConditionEvaluator>,
    then_run: Box<dyn RuleEvaluator>,
}

impl RuleEvaluator for Conditional {
    fn try_apply(&mut self, ctx: &MaterialContext, x: i32, y: i32, z: i32) -> Option<Block> {
        if self.condition.test(ctx) {
            self.then_run.try_apply(ctx, x, y, z)
        } else {
            None
        }
    }
}
