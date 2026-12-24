//! The generic rules: `block`, `sequence` and `condition`.

use super::{ConditionEvaluator, MaterialCondition, MaterialContext, MaterialRule, RuleEvaluator};
use crate::vanilla::worldgen::terrain::Block;

/// `block`: always this state.
pub struct BlockRule(pub Block);

impl MaterialRule for BlockRule {
    fn compile(&self, _ctx: &mut MaterialContext) -> Box<dyn RuleEvaluator> {
        Box::new(Always(self.0))
    }
}

struct Always(Block);

impl RuleEvaluator for Always {
    fn try_apply(&mut self, _: &MaterialContext, _: i32, _: i32, _: i32) -> Option<Block> {
        Some(self.0)
    }
}

/// `sequence`: the first rule that gives a block.
pub struct SequenceRule(pub Vec<Box<dyn MaterialRule>>);

impl MaterialRule for SequenceRule {
    fn compile(&self, ctx: &mut MaterialContext) -> Box<dyn RuleEvaluator> {
        let mut rules: Vec<_> = self.0.iter().map(|r| r.compile(ctx)).collect();
        rules.retain(|r| !r.never());
        match rules.pop() {
            Some(only) if rules.is_empty() => only,
            last => {
                rules.extend(last);
                Box::new(Sequence(rules))
            }
        }
    }
}

struct Sequence(Vec<Box<dyn RuleEvaluator>>);

impl RuleEvaluator for Sequence {
    fn try_apply(&mut self, ctx: &MaterialContext, x: i32, y: i32, z: i32) -> Option<Block> {
        self.0.iter_mut().find_map(|r| r.try_apply(ctx, x, y, z))
    }

    fn never(&self) -> bool {
        self.0.is_empty()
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
        let condition = self.condition.compile(ctx);
        match condition.constant() {
            Some(false) => Box::new(Sequence(Vec::new())),
            Some(true) => self.then_run.compile(ctx),
            None => Box::new(Conditional {
                condition,
                then_run: self.then_run.compile(ctx),
            }),
        }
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
