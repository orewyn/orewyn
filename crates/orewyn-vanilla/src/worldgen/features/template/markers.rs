//! The data markers of a template, which its structure piece handles after placing it.

use orewyn_world::{Compound, Tag};

use super::Template;
use super::place::position_seed;
use super::settings::Placement;
use crate::worldgen::features::feature::Ctx;
use crate::worldgen::random::{LegacyRandom, RandomSource};

impl Template {
    /// The data markers (structure blocks in `DATA` mode) that the placement puts inside its
    /// bounds, with their metadata, in the order vanilla handles them.
    pub(in crate::worldgen::features) fn markers(
        &self,
        ctx: &Ctx,
        at: [i32; 3],
        placement: &Placement,
    ) -> Vec<([i32; 3], String)> {
        let count = self.palettes.len().max(1) as i32;
        let palette = LegacyRandom::new(position_seed(at)).next_int_bounded(count);
        let registry = &ctx.region.shared.registry;
        let text = |nbt: &Compound, key: &str| match nbt.get(key) {
            Some(Tag::String(v)) => v.clone(),
            _ => String::new(),
        };
        self.palettes
            .get(palette as usize)
            .into_iter()
            .flatten()
            .filter(|b| registry.name(b.state) == "minecraft:structure_block")
            .filter_map(|b| {
                let turned = placement.transform(b.pos);
                let pos = [0, 1, 2].map(|i| at[i] + turned[i]);
                let nbt = b.nbt.as_ref().filter(|n| text(n, "mode") == "DATA")?;
                placement.allows(pos).then(|| (pos, text(nbt, "metadata")))
            })
            .collect()
    }
}
