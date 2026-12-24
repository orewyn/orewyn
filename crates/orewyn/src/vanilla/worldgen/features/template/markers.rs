//! The data markers and jigsaw blocks of a template, which its structure piece handles after
//! placing it.

use crate::vanilla::worldgen::math::java;
use orewyn_shared::world::{Compound, Tag};

use super::Template;
use super::place::position_seed;
use super::settings::Placement;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

impl Template {
    /// The data markers (structure blocks in `DATA` mode) that the placement puts inside its
    /// bounds, with their metadata, in the order vanilla handles them.
    pub(in crate::vanilla::worldgen::features) fn markers(
        &self,
        ctx: &Ctx,
        at: [i32; 3],
        placement: &Placement,
    ) -> Vec<([i32; 3], String)> {
        self.special(ctx, at, placement, "minecraft:structure_block")
            .filter(|(_, nbt)| text(nbt, "mode") == "DATA")
            .map(|(pos, nbt)| (pos, text(nbt, "metadata")))
            .collect()
    }

    /// The jigsaw blocks that the placement puts inside its bounds, with the block each one
    /// stands for (`final_state`).
    pub(in crate::vanilla::worldgen::features) fn final_states(
        &self,
        ctx: &Ctx,
        at: [i32; 3],
        placement: &Placement,
    ) -> Vec<([i32; 3], String)> {
        self.special(ctx, at, placement, "minecraft:jigsaw")
            .map(|(pos, nbt)| (pos, text(nbt, "final_state")))
            .collect()
    }

    /// The blocks of `name` that carry data and land inside the bounds.
    fn special<'a>(
        &'a self,
        ctx: &'a Ctx,
        at: [i32; 3],
        placement: &'a Placement<'a>,
        name: &'static str,
    ) -> impl Iterator<Item = ([i32; 3], &'a Compound)> {
        let count = java::count(self.palettes.len().max(1));
        let palette = LegacyRandom::new(position_seed(at)).next_int_bounded(count);
        let registry = &ctx.region.shared.registry;
        self.palettes
            .get(java::index(palette))
            .into_iter()
            .flatten()
            .filter(move |b| registry.name(b.state) == name)
            .filter_map(move |b| {
                let turned = placement.transform(b.pos);
                let pos = [0, 1, 2].map(|i| at[i] + turned[i]);
                let nbt = b.nbt.as_deref()?;
                placement.allows(pos).then_some((pos, nbt))
            })
    }
}

fn text(nbt: &Compound, key: &str) -> String {
    match nbt.get(key) {
        Some(Tag::String(v)) => v.clone(),
        _ => String::new(),
    }
}
