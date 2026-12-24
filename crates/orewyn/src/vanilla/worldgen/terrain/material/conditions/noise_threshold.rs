//! `noise_threshold`: a noise value inside a range.

use std::sync::Arc;

use crate::vanilla::worldgen::noise::{Noise, NoiseStack};
use crate::vanilla::worldgen::terrain::material::{
    ConditionEvaluator, LazyXz, LazyY, MaterialCondition, MaterialContext,
};

/// `noise_threshold`.
pub struct NoiseThreshold {
    /// The noise.
    pub noise: Arc<NoiseStack>,
    /// The lowest value that counts.
    pub min_threshold: f64,
    /// The highest value that counts.
    pub max_threshold: f64,
    /// Whether the noise is sampled at the block's Y, or at 0.
    pub is_3d: bool,
}

impl MaterialCondition for NoiseThreshold {
    fn compile(&self, _ctx: &mut MaterialContext) -> Box<dyn ConditionEvaluator> {
        Box::new(Eval {
            noise: Arc::clone(&self.noise),
            min: self.min_threshold,
            max: self.max_threshold,
            is_3d: self.is_3d,
            cache_2d: LazyXz::new(),
            cache_3d: LazyY::new(),
        })
    }
}

struct Eval {
    noise: Arc<NoiseStack>,
    min: f64,
    max: f64,
    is_3d: bool,
    cache_2d: LazyXz<f64>,
    cache_3d: LazyY<f64>,
}

impl ConditionEvaluator for Eval {
    fn test(&mut self, ctx: &MaterialContext) -> bool {
        let noise = &self.noise;
        let (x, z) = (f64::from(ctx.block_x()), f64::from(ctx.block_z()));
        let value = if self.is_3d {
            let y = f64::from(ctx.block_y());
            self.cache_3d.get(ctx, || f64::from(noise.get3(x, y, z)))
        } else {
            self.cache_2d.get(ctx, || f64::from(noise.get3(x, 0.0, z)))
        };
        value >= self.min && value <= self.max
    }
}
