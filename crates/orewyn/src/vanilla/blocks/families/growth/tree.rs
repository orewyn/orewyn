//! Saplings and propagules grow the tree features of world generation in the running world.

pub(super) mod plot;

use std::path::Path;
use std::sync::Arc;

use orewyn_shared::world::behaviour::Side;
use orewyn_shared::world::ticks::Reaction;

use super::{Cx, Dice, Growth, off, set};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::Library;

/// The tree features of world generation.
pub(crate) struct Trees(pub(crate) Arc<Library>);

impl Trees {
    /// The library of the data directory, which world generation shares.
    pub(crate) fn load(
        vanilla_dir: &Path,
        tags: &orewyn_datapack::Tags,
    ) -> Result<Self, DataError> {
        crate::vanilla::worldgen::features::library_of(vanilla_dir, tags).map(Self)
    }
}

/// `TreeGrower`: the features of one kind of sapling, with their weights.
struct Grower {
    trees: &'static [(&'static str, u32)],
    mega: &'static [(&'static str, u32)],
    flowers: &'static [(&'static str, u32)],
}

/// The grower of a sapling block.
fn grower(block: &str) -> Option<Grower> {
    let of = |trees, mega, flowers| {
        Some(Grower {
            trees,
            mega,
            flowers,
        })
    };
    match block.strip_prefix("minecraft:")? {
        "oak_sapling" => of(
            &[("oak", 9), ("fancy_oak", 1)],
            &[],
            &[("oak_bees_005", 9), ("fancy_oak_bees_005", 1)],
        ),
        "spruce_sapling" => of(
            &[("spruce", 1)],
            &[("mega_spruce", 1), ("mega_pine", 1)],
            &[],
        ),
        "mangrove_propagule" => of(&[("mangrove", 15), ("tall_mangrove", 85)], &[], &[]),
        "birch_sapling" => of(&[("birch", 1)], &[], &[("birch_bees_005", 1)]),
        "jungle_sapling" => of(
            &[("jungle_tree_no_vine", 1)],
            &[("mega_jungle_tree", 1)],
            &[],
        ),
        "acacia_sapling" => of(&[("acacia", 1)], &[], &[]),
        "cherry_sapling" => of(&[("cherry", 1)], &[], &[("cherry_bees_005", 1)]),
        "dark_oak_sapling" => of(&[], &[("dark_oak", 1)], &[]),
        "pale_oak_sapling" => of(&[], &[("pale_oak_bonemeal", 1)], &[]),
        "poplar_sapling" => of(
            &[
                ("red_poplar", 1),
                ("orange_poplar", 1),
                ("yellow_poplar", 1),
            ],
            &[],
            &[],
        ),
        _ => None,
    }
}

fn choose(dice: &mut Dice<'_>, from: &[(&'static str, u32)]) -> Option<&'static str> {
    let total = from.iter().map(|(_, w)| w).sum();
    let mut at = dice.below(total);
    from.iter().find_map(|(name, weight)| {
        let hit = at < *weight;
        at = at.saturating_sub(*weight);
        hit.then_some(*name)
    })
}

/// The corner of a 2 by 2 square of this sapling that holds it, the lowest x and z.
fn square(cx: Cx<'_>) -> Option<(i32, i32)> {
    let same = |dx, dz| cx.w.same_block(cx.at(off(cx.pos, dx, 0, dz)), cx.state);
    [(0, 0), (0, -1), (-1, 0), (-1, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            same(dx, dz) && same(dx + 1, dz) && same(dx, dz + 1) && same(dx + 1, dz + 1)
        })
}

/// Whether a flower is in the 5 by 3 by 5 blocks around, which gives trees with bee nests.
fn flowers(cx: Cx<'_>) -> bool {
    (-2..=2).any(|dx| {
        (-1..=1).any(|dy| (-2..=2).any(|dz| cx.w.tagged(cx.at(off(cx.pos, dx, dy, dz)), "flowers")))
    })
}

/// Nothing changes where the tree has no room.
pub(super) fn grow(cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
    let Some(grower) = grower(cx.w.name(cx.state)) else {
        return Reaction::default();
    };
    let mega = choose(dice, grower.mega).zip(square(cx));
    let (feature, saplings, origin) = if let Some((feature, (dx, dz))) = mega {
        let at = off(cx.pos, dx, 0, dz);
        let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, z)| off(at, x, 0, z));
        (feature, four.to_vec(), at)
    } else {
        let from = if flowers(cx) && !grower.flowers.is_empty() {
            grower.flowers
        } else {
            grower.trees
        };
        let Some(feature) = choose(dice, from) else {
            return Reaction::default();
        };
        (feature, vec![cx.pos], cx.pos)
    };
    let seed = dice.0.next_u64().cast_signed();
    let blocks = plot::feature(cx, &cx.trees.0, feature, origin, &saplings, seed);
    if blocks.is_empty() {
        Reaction::default()
    } else {
        cx.grow(blocks)
    }
}

/// The first time the sapling only gets ready.
pub(super) fn advance(cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
    if cx.w.prop(cx.state, "stage") == "0" {
        set(vec![(cx.pos, cx.w.with(cx.state, "stage", "1"))])
    } else {
        grow(cx, dice)
    }
}

pub(crate) struct Sapling;

impl Growth for Sapling {
    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        if cx.daylight(Side::Up.from(cx.pos)) < 9 || !dice.one_in(7) {
            return Reaction::default();
        }
        advance(cx, dice)
    }
}

/// A hanging propagule ripens; a planted one is a sapling that needs no light.
pub(crate) struct Propagule;

impl Growth for Propagule {
    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        if cx.w.prop(cx.state, "hanging") != "true" {
            return if dice.one_in(7) {
                advance(cx, dice)
            } else {
                Reaction::default()
            };
        }
        let age = cx.number(cx.state, "age");
        if age >= 4 {
            return Reaction::default();
        }
        cx.grow(vec![(cx.pos, cx.set_number(cx.state, "age", age + 1))])
    }
}
