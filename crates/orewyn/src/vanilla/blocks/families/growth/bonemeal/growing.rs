//! Bone meal on the plants that grow in a line: kelp, the vines and bamboo.

use orewyn_shared::world::behaviour::{BlockView, Pos, Side};
use orewyn_shared::world::ticks::Reaction;

use crate::vanilla::blocks::families::growth::{Cx, Dice, bamboo, off, plants};

/// Cave vines get berries; kelp and the other vines grow from their head.
pub(super) fn growing(cx: Cx<'_>, dice: &mut Dice<'_>) -> Option<Reaction> {
    if !cx.w.prop(cx.state, "berries").is_empty() {
        return (cx.w.prop(cx.state, "berries") == "false")
            .then(|| cx.grow(vec![(cx.pos, cx.w.with(cx.state, "berries", "true"))]));
    }
    let name = cx.w.name(cx.state);
    let &(head, _, side) = plants::PLANTS.iter().find(|p| p.0 == name || p.1 == name)?;
    let mut pos = cx.pos;
    while cx.w.name(cx.at(pos)) != head {
        if !cx.w.same_block(cx.at(pos), cx.state) {
            return None;
        }
        pos = side.from(pos);
    }
    let tip = Cx {
        pos,
        state: cx.at(pos),
        ..cx
    };
    let count = if head == "minecraft:kelp" {
        1
    } else {
        // The number of vine blocks that bone meal grows.
        let (mut chance, mut count) = (1.0_f32, 0);
        while dice.chance(chance) {
            chance *= 0.826;
            count += 1;
        }
        count
    };
    let mut age = tip.number(tip.state, "age");
    let mut blocks = Vec::new();
    for _ in 0..count {
        pos = side.from(pos);
        if !plants::takes(tip, pos) {
            break;
        }
        age = (age + 1).min(25);
        blocks.push((pos, cx.set_number(tip.state, "age", age)));
    }
    (!blocks.is_empty()).then(|| cx.grow(blocks))
}

pub(super) fn shoot(cx: Cx<'_>) -> Option<Reaction> {
    let above = Side::Up.from(cx.pos);
    let stalk =
        cx.w.with(cx.default_of("minecraft:bamboo"), "leaves", "small");
    cx.empty(above).then(|| cx.grow(vec![(above, stalk)]))
}

/// The world with the blocks that a first growth set.
struct Grown<'a> {
    under: &'a dyn BlockView,
    blocks: &'a [(Pos, u32)],
}

impl BlockView for Grown<'_> {
    fn state(&self, pos: Pos) -> Option<u32> {
        let set = self.blocks.iter().rev().find(|(p, _)| *p == pos);
        set.map_or_else(|| self.under.state(pos), |(_, s)| Some(*s))
    }
}

/// One or two new blocks on top of the stalk.
pub(super) fn stalk(cx: Cx<'_>, dice: &mut Dice<'_>) -> Option<Reaction> {
    let above = cx.run(Side::Up, 16);
    let height = above + cx.run(Side::Down, 16) + 1;
    let mut top = off(cx.pos, 0, i32::try_from(above).unwrap_or(0), 0);
    let mut blocks: Vec<(Pos, u32)> = Vec::new();
    for height in (height..).take(1 + dice.below(2) as usize) {
        let view = Grown {
            under: cx.w.view,
            blocks: &blocks,
        };
        let w = crate::vanilla::blocks::level::World {
            data: cx.w.data,
            view: &view,
        };
        let next = Cx {
            w,
            pos: top,
            state: w.get(top),
            trees: cx.trees,
        };
        let over = Side::Up.from(top);
        if height >= 16 || w.prop(next.state, "stage") == "1" || !next.empty(over) {
            break;
        }
        let grown = bamboo::grow(next, dice, height);
        blocks.extend(grown.changes.into_iter().flat_map(|c| c.blocks));
        top = over;
    }
    (!blocks.is_empty()).then(|| cx.grow(blocks))
}
