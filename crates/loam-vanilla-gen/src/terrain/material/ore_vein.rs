//! `ore_vein`: veins of ore with a filler, from three density functions.

use super::{MaterialContext, MaterialRule, RuleEvaluator};
use crate::density::Sampler;
use crate::random::{PositionalFactory, RandomSource, XoroshiroFactory};
use crate::terrain::{Block, Bound};
use crate::volume::Volume;

/// `OreVeinRule`.
pub struct OreVeinRule {
    /// The ore block.
    pub ore_block: Block,
    /// The raw ore block, with `raw_ore_chance`.
    pub raw_ore_block: Block,
    /// The filler between the ore.
    pub filler_block: Block,
    /// The chance of a raw ore block instead of ore.
    pub raw_ore_chance: f32,
    /// Where a vein is and how strong.
    pub density: Sampler,
    /// How much of a vein is ore.
    pub richness: Sampler,
    /// Where the filler leaves gaps.
    pub filler_gap: Sampler,
    /// The factory of `minecraft:ore`.
    pub random: XoroshiroFactory,
    /// The chunk's volume, which `density` and `richness` are sampled over before use.
    pub volume: Volume,
}

/// A density function read from a prefilled buffer where the position is inside it.
struct Getter {
    sampler: Sampler,
    buffer: Option<Vec<f32>>,
    volume: Volume,
}

impl Getter {
    fn new(sampler: Sampler, volume: Volume, prefill: bool) -> Self {
        let buffer = prefill.then(|| Bound::sample_volume(&sampler, &volume));
        Self {
            sampler,
            buffer,
            volume,
        }
    }

    fn get(&self, x: i32, y: i32, z: i32) -> f32 {
        if let Some(buffer) = &self.buffer {
            let v = &self.volume;
            let (rx, ry, rz) = (x - v.min_x, y - v.min_y, z - v.min_z);
            if rx >= 0 && ry >= 0 && rz >= 0 {
                let (ix, iy, iz) = (rx as usize, ry as usize, rz as usize);
                if ix < v.size_x && iy < v.size_y && iz < v.size_z {
                    return buffer[v.index(ix, iy, iz)];
                }
            }
        }
        self.sampler.sample_value(x, y, z)
    }
}

struct Evaluator {
    rule: Block,
    raw: Block,
    filler: Block,
    raw_chance: f32,
    density: Getter,
    richness: Getter,
    gap: Getter,
    random: XoroshiroFactory,
}

impl MaterialRule for OreVeinRule {
    fn compile(&self, _ctx: &mut MaterialContext) -> Box<dyn RuleEvaluator> {
        Box::new(Evaluator {
            rule: self.ore_block.clone(),
            raw: self.raw_ore_block.clone(),
            filler: self.filler_block.clone(),
            raw_chance: self.raw_ore_chance,
            density: Getter::new(self.density.clone(), self.volume, true),
            richness: Getter::new(self.richness.clone(), self.volume, true),
            gap: Getter::new(self.filler_gap.clone(), self.volume, false),
            random: self.random,
        })
    }
}

impl RuleEvaluator for Evaluator {
    fn try_apply(&mut self, _: &MaterialContext, x: i32, y: i32, z: i32) -> Option<Block> {
        let density = self.density.get(x, y, z);
        if density <= 0.0 {
            return None;
        }
        let mut random = self.random.at(x, y, z);
        if random.next_float() > density {
            return None;
        }
        let richness = self.richness.get(x, y, z);
        if random.next_float() < richness && self.gap.get(x, y, z) < 0.0 {
            Some(if random.next_float() < self.raw_chance {
                self.raw.clone()
            } else {
                self.rule.clone()
            })
        } else {
            Some(self.filler.clone())
        }
    }
}
