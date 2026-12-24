//! The conditions that read the context directly.

use std::sync::Arc;

use crate::vanilla::worldgen::terrain::material::{
    ConditionEvaluator, LazyXz, LazyY, MaterialCondition, MaterialContext,
};

/// `biome`: the biome at the block is one of these ids.
pub struct Biome(pub Vec<String>);

impl MaterialCondition for Biome {
    fn compile(&self, ctx: &mut MaterialContext) -> Box<dyn ConditionEvaluator> {
        // Most chunks have few biomes: a list that names none of them, or all of them,
        // needs no lookup for each block.
        if let Some(here) = ctx.env().and_then(|env| env.chunk_biomes()) {
            let listed = |biome: &&Arc<str>| self.0.iter().any(|b| **b == ***biome);
            let found = here.iter().filter(listed).count();
            if found == 0 || found == here.len() {
                return Box::new(Constant(found != 0));
            }
        }
        Box::new(BiomeEval {
            biomes: self.0.clone(),
            cache: LazyY::new(),
        })
    }
}

struct Constant(bool);

impl ConditionEvaluator for Constant {
    fn test(&mut self, _ctx: &MaterialContext) -> bool {
        self.0
    }

    fn constant(&self) -> Option<bool> {
        Some(self.0)
    }
}

struct BiomeEval {
    biomes: Vec<String>,
    cache: LazyY<bool>,
}

impl ConditionEvaluator for BiomeEval {
    fn test(&mut self, ctx: &MaterialContext) -> bool {
        let biomes = &self.biomes;
        self.cache.get(ctx, || {
            let here = ctx.biome();
            biomes.iter().any(|b| **b == *here)
        })
    }
}

/// `not`: the other way round.
pub struct Not(pub Box<dyn MaterialCondition>);

impl MaterialCondition for Not {
    fn compile(&self, ctx: &mut MaterialContext) -> Box<dyn ConditionEvaluator> {
        Box::new(NotEval(self.0.compile(ctx)))
    }
}

struct NotEval(Box<dyn ConditionEvaluator>);

impl ConditionEvaluator for NotEval {
    fn test(&mut self, ctx: &MaterialContext) -> bool {
        !self.0.test(ctx)
    }

    fn constant(&self) -> Option<bool> {
        self.0.constant().map(|value| !value)
    }
}

/// `steep`: the column's top changes by 4 or more to a neighbour.
pub struct Steep;

impl MaterialCondition for Steep {
    fn compile(&self, _ctx: &mut MaterialContext) -> Box<dyn ConditionEvaluator> {
        Box::new(PerColumn {
            cache: LazyXz::new(),
            compute: |ctx| ctx.surface_gradient_x() <= -4 || ctx.surface_gradient_z() >= 4,
        })
    }
}

/// `hole`: the surface depth is 0 or less.
pub struct Hole;

impl MaterialCondition for Hole {
    fn compile(&self, _ctx: &mut MaterialContext) -> Box<dyn ConditionEvaluator> {
        Box::new(PerColumn {
            cache: LazyXz::new(),
            compute: |ctx| ctx.surface_depth() <= 0,
        })
    }
}

struct PerColumn {
    cache: LazyXz<bool>,
    compute: fn(&MaterialContext) -> bool,
}

impl ConditionEvaluator for PerColumn {
    fn test(&mut self, ctx: &MaterialContext) -> bool {
        let compute = self.compute;
        self.cache.get(ctx, || compute(ctx))
    }
}

/// `above_preliminary_surface`: the block is at or above the lowest block the surface reaches.
pub struct AbovePreliminarySurface;

impl MaterialCondition for AbovePreliminarySurface {
    fn compile(&self, _ctx: &mut MaterialContext) -> Box<dyn ConditionEvaluator> {
        Box::new(AboveEval)
    }
}

struct AboveEval;

impl ConditionEvaluator for AboveEval {
    fn test(&mut self, ctx: &MaterialContext) -> bool {
        ctx.block_y() >= ctx.min_surface_level()
    }
}

/// `temperature`: cold enough for snow at the block. Not cached, as in vanilla.
pub struct Temperature;

impl MaterialCondition for Temperature {
    fn compile(&self, _ctx: &mut MaterialContext) -> Box<dyn ConditionEvaluator> {
        Box::new(TemperatureEval)
    }
}

struct TemperatureEval;

impl ConditionEvaluator for TemperatureEval {
    fn test(&mut self, ctx: &MaterialContext) -> bool {
        let Some(env) = ctx.env() else { return false };
        let biome: Arc<str> = ctx.biome();
        // ponytail: a biome whose file cannot be read counts as warm. The loader reads every
        // biome of the world before generation, so this cannot happen on a valid world.
        env.temperature(&biome).is_ok_and(|t| {
            t.cold_enough_to_snow(ctx.block_x(), ctx.block_y(), ctx.block_z(), ctx.sea_level())
        })
    }
}

/// `y_above`: the block, plus the stone depth when asked, is at or above an anchor plus a
/// multiple of the surface depth.
pub struct YAbove {
    /// The anchor, resolved to a Y.
    pub anchor_y: i32,
    /// The multiple of the surface depth that is added.
    pub surface_depth_multiplier: i32,
    /// Whether the stone depth above counts.
    pub add_stone_depth: bool,
}

impl MaterialCondition for YAbove {
    fn compile(&self, _ctx: &mut MaterialContext) -> Box<dyn ConditionEvaluator> {
        Box::new(YEval {
            anchor_y: self.anchor_y,
            multiplier: self.surface_depth_multiplier,
            add_stone_depth: self.add_stone_depth,
            cache: LazyY::new(),
        })
    }
}

struct YEval {
    anchor_y: i32,
    multiplier: i32,
    add_stone_depth: bool,
    cache: LazyY<bool>,
}

impl ConditionEvaluator for YEval {
    fn test(&mut self, ctx: &MaterialContext) -> bool {
        let (anchor_y, multiplier, add) = (self.anchor_y, self.multiplier, self.add_stone_depth);
        self.cache.get(ctx, || {
            let stone = if add { ctx.stone_depth_above() } else { 0 };
            ctx.block_y() + stone >= anchor_y + ctx.surface_depth() * multiplier
        })
    }
}

/// `water`: the block is not under water deeper than the offset allows.
pub struct Water {
    /// Blocks added to the water height.
    pub offset: i32,
    /// The multiple of the surface depth that is added.
    pub surface_depth_multiplier: i32,
    /// Whether the stone depth above counts.
    pub add_stone_depth: bool,
}

impl MaterialCondition for Water {
    fn compile(&self, _ctx: &mut MaterialContext) -> Box<dyn ConditionEvaluator> {
        Box::new(WaterEval {
            offset: self.offset,
            multiplier: self.surface_depth_multiplier,
            add_stone_depth: self.add_stone_depth,
            cache: LazyY::new(),
        })
    }
}

struct WaterEval {
    offset: i32,
    multiplier: i32,
    add_stone_depth: bool,
    cache: LazyY<bool>,
}

impl ConditionEvaluator for WaterEval {
    fn test(&mut self, ctx: &MaterialContext) -> bool {
        let (offset, multiplier, add) = (self.offset, self.multiplier, self.add_stone_depth);
        self.cache.get(ctx, || {
            let stone = if add { ctx.stone_depth_above() } else { 0 };
            ctx.water_height() == i32::MIN
                || ctx.block_y() + stone
                    >= ctx.water_height() + offset + ctx.surface_depth() * multiplier
        })
    }
}
