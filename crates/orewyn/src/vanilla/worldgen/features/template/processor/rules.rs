//! `RuleProcessor` and its rules.

use crate::vanilla::worldgen::math::java;
use std::sync::Arc;

use orewyn_shared::world::Tag;

use super::{Info, Placement};
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::predicate::RuleTest;
use crate::vanilla::worldgen::features::registry::State;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// `PosRuleTest`.
pub(in crate::vanilla::worldgen::features) enum PosTest {
    Always,
    /// `linear_pos` and `axis_aligned_linear_pos`: a chance that changes with the distance
    /// from the reference position, along one axis or along all three.
    Linear {
        chance: (f32, f32),
        distance: (i32, i32),
        axis: Option<usize>,
    },
}

/// `RuleBlockEntityModifier`.
pub(in crate::vanilla::worldgen::features) enum Modifier {
    Passthrough,
    Clear,
    /// `append_loot`: the loot table and a seed.
    AppendLoot(String),
}

/// One rule of a `rule` processor.
pub(in crate::vanilla::worldgen::features) struct Rule {
    pub(in crate::vanilla::worldgen::features) input: RuleTest,
    pub(in crate::vanilla::worldgen::features) location: RuleTest,
    pub(in crate::vanilla::worldgen::features) position: PosTest,
    pub(in crate::vanilla::worldgen::features) output: State,
    pub(in crate::vanilla::worldgen::features) modifier: Modifier,
}

impl PosTest {
    fn test(&self, at: [i32; 3], reference: [i32; 3], random: &mut LegacyRandom) -> bool {
        let Self::Linear {
            chance,
            distance,
            axis,
        } = self
        else {
            return true;
        };
        let apart = [0, 1, 2].map(|a| (at[a] - reference[a]).abs());
        let far = axis.map_or(apart.iter().sum(), |a| apart[a]);
        let draw = random.next_float();
        let step = java::i2f(far.wrapping_sub(distance.0))
            / java::i2f(distance.1.wrapping_sub(distance.0));
        let limit = if step < 0.0 {
            chance.0
        } else if step > 1.0 {
            chance.1
        } else {
            chance.0 + step * (chance.1 - chance.0)
        };
        draw <= limit
    }
}

/// The first rule whose tests pass decides the block.
pub(super) fn apply(rules: &[Rule], ctx: &mut Ctx, mut info: Info, placement: &Placement) -> Info {
    let [x, y, z] = info.pos;
    let mut random = LegacyRandom::new(super::position_seed(info.pos));
    let found = ctx.region.get(x, y, z);
    let rule = rules.iter().find(|rule| {
        rule.input.test(ctx.region, info.state, y, &mut random)
            && rule.location.test(ctx.region, found, y, &mut random)
            && rule
                .position
                .test(info.pos, placement.reference, &mut random)
    });
    let Some(rule) = rule else {
        return info;
    };
    info.state = rule.output;
    match &rule.modifier {
        Modifier::Passthrough => {}
        Modifier::Clear => info.nbt = Some(Arc::default()),
        Modifier::AppendLoot(table) => {
            let mut nbt = info
                .nbt
                .take()
                .map_or_else(Default::default, |n| (*n).clone());
            nbt.insert("LootTable".to_owned(), Tag::String(table.clone()));
            nbt.insert("LootTableSeed".to_owned(), Tag::Long(random.next_long()));
            info.nbt = Some(Arc::new(nbt));
        }
    }
    info
}
