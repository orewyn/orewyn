//! `vertical_gradient`: true below one Y, false above another, random in between.

use crate::vanilla::worldgen::random::{PositionalFactory, RandomSource, WorldFactory};
use crate::vanilla::worldgen::terrain::material::{
    ConditionEvaluator, LazyY, MaterialCondition, MaterialContext,
};

/// `vertical_gradient`.
pub struct VerticalGradient {
    /// The Y at and below which the condition is true.
    pub true_at_and_below: i32,
    /// The Y at and above which the condition is false.
    pub false_at_and_above: i32,
    /// The random factory of `random_name`.
    pub factory: WorldFactory,
}

impl MaterialCondition for VerticalGradient {
    fn compile(&self, _ctx: &mut MaterialContext) -> Box<dyn ConditionEvaluator> {
        Box::new(Eval {
            true_at: self.true_at_and_below,
            false_at: self.false_at_and_above,
            factory: self.factory,
            cache: LazyY::new(),
        })
    }
}

struct Eval {
    true_at: i32,
    false_at: i32,
    factory: WorldFactory,
    cache: LazyY<bool>,
}

impl ConditionEvaluator for Eval {
    fn test(&mut self, ctx: &MaterialContext) -> bool {
        let (true_at, false_at, factory) = (self.true_at, self.false_at, self.factory);
        self.cache.get(ctx, || {
            let y = ctx.block_y();
            if y <= true_at {
                true
            } else if y >= false_at {
                false
            } else {
                // `Mth.map(y, trueAt, falseAt, 1.0, 0.0)` is `lerp(inverseLerp(...), 1.0, 0.0)`.
                let alpha = (f64::from(y) - f64::from(true_at))
                    / (f64::from(false_at) - f64::from(true_at));
                let probability = 1.0 + alpha * (0.0 - 1.0);
                let mut random = factory.at(ctx.block_x(), y, ctx.block_z());
                f64::from(random.next_float()) < probability
            }
        })
    }
}
