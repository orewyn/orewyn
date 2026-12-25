//! Golems and the wither, built of blocks (`CarvedPumpkinBlock`, `WitherSkullBlock`).
//!
//! `ponytail:` a copper golem takes no weathering from its block. Upgrade path: the metadata
//! of copper golems.

use orewyn_shared::world::behaviour::{BlockView, Builds, Pos, Side};
use orewyn_shared::world::ticks::Reaction;

use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::{VanillaBlocks, sounds};
use crate::vanilla::worldgen::features::State;

const PUMPKINS: &[&str] = &["minecraft:carved_pumpkin", "minecraft:jack_o_lantern"];
const SKULLS: &[&str] = &[
    "minecraft:wither_skeleton_skull",
    "minecraft:wither_skeleton_wall_skull",
];

/// One shape of vanilla's `BlockPattern`: rows from the top, where `^` is a head, `#` a block
/// of the body, `~` air and a space anything.
struct Shape {
    mob: &'static str,
    heads: &'static [&'static str],
    rows: &'static [&'static str],
    body: fn(&World<'_>, State) -> bool,
    /// The column and row where the mob appears, and how far above that block's floor.
    feet: (i32, i32, f64),
}

const SHAPES: [Shape; 4] = [
    Shape {
        mob: "snow_golem",
        heads: PUMPKINS,
        rows: &["^", "#", "#"],
        body: |w, s| w.name(s) == "minecraft:snow_block",
        feet: (0, 2, 0.05),
    },
    Shape {
        mob: "iron_golem",
        heads: PUMPKINS,
        rows: &["~^~", "###", "~#~"],
        body: |w, s| w.name(s) == "minecraft:iron_block",
        feet: (1, 2, 0.05),
    },
    Shape {
        mob: "copper_golem",
        heads: PUMPKINS,
        rows: &["^", "#"],
        body: |w, s| w.tagged(s, "copper"),
        feet: (0, 0, 0.05),
    },
    Shape {
        mob: "wither",
        heads: SKULLS,
        rows: &["^^^", "###", "~#~"],
        body: |w, s| w.tagged(s, "wither_summon_base_blocks"),
        feet: (1, 2, 0.55),
    },
];

/// Upright first, then every other way up that vanilla finds.
const SIDES: [Side; 6] = [
    Side::Up,
    Side::Down,
    Side::North,
    Side::South,
    Side::West,
    Side::East,
];

/// A shape laid into the world: its top left corner and the ways its columns and rows go.
#[derive(Clone, Copy)]
struct Laid {
    origin: Pos,
    right: Side,
    up: Side,
}

fn step(pos: Pos, side: Side, times: i32) -> Pos {
    let next = side.from(pos);
    std::array::from_fn(|a| pos[a] + (next[a] - pos[a]) * times)
}

impl Laid {
    fn cell(self, x: i32, y: i32) -> Pos {
        step(step(self.origin, self.right, x), self.up, -y)
    }
}

/// The cells of a shape: column, row and what belongs there.
fn cells(shape: &Shape) -> impl Iterator<Item = (i32, i32, char)> {
    (0..).zip(shape.rows).flat_map(|(y, row)| {
        let columns = (0..).zip(row.chars());
        columns.map(move |(x, c)| (x, y, c))
    })
}

/// A head that is being looked at, which may not be in the world yet.
struct Head<'a> {
    w: World<'a>,
    pos: Pos,
    state: State,
}

impl Head<'_> {
    fn at(&self, pos: Pos) -> State {
        if pos == self.pos {
            self.state
        } else {
            self.w.get(pos)
        }
    }

    /// Where `shape` lies with this head in its top row. `any_head` takes whatever is where
    /// the heads go.
    fn find(&self, shape: &Shape, any_head: bool) -> Option<Laid> {
        let fits = |laid: Laid| {
            cells(shape).all(|(x, y, c)| {
                let state = self.at(laid.cell(x, y));
                match c {
                    '^' => any_head || shape.heads.contains(&self.w.name(state)),
                    '#' => (shape.body)(&self.w, state),
                    '~' => self.w.tagged(state, "air"),
                    _ => true,
                }
            })
        };
        let heads = cells(shape).filter(|&(_, _, c)| c == '^');
        heads.into_iter().find_map(|(hx, hy, _)| {
            SIDES.into_iter().find_map(|up| {
                let across = SIDES.into_iter();
                let mut across = across.filter(|&r| r != up && r != up.opposite());
                across.find_map(|right| {
                    let origin = step(step(self.pos, right, -hx), up, hy);
                    Some(Laid { origin, right, up }).filter(|&l| fits(l))
                })
            })
        })
    }

    /// The blocks of the shape go and its mob appears.
    fn wake(&self, shape: &Shape, laid: Laid) -> Reaction {
        let mut reaction = Reaction::default();
        for (x, y, _) in cells(shape) {
            let (pos, state) = (laid.cell(x, y), self.at(laid.cell(x, y)));
            if self.w.tagged(state, "air") {
                continue;
            }
            let effect = sounds::break_effect(&self.w, state);
            reaction.effects.extend(effect.map(|e| (pos, e)));
            // A dispenser's head was never set.
            if self.w.tagged(self.w.get(pos), "air") {
                continue;
            }
            let chest = (shape.mob == "copper_golem" && y == 1).then(|| self.chest(state));
            reaction
                .blocks
                .push((pos, chest.flatten().unwrap_or(self.w.data.air)));
        }
        let (x, y, above) = shape.feet;
        let [px, py, pz] = laid.cell(x, y).map(f64::from);
        // The wither turns by the axis that its shape does not span.
        let spans_x = [laid.right, laid.up]
            .iter()
            .any(|s| matches!(s, Side::West | Side::East));
        let yaw = if shape.mob == "wither" && spans_x {
            90.0
        } else {
            0.0
        };
        let feet = [px + 0.5, py + above, pz + 0.5];
        reaction.spawns.push((shape.mob, feet, yaw));
        reaction
    }

    /// The copper chest that is left of a golem's copper block, facing as its head did.
    ///
    /// `ponytail:` it joins no chest beside it. Upgrade path: the chest family's joining.
    fn chest(&self, block: State) -> Option<State> {
        let name = self.w.name(block);
        let name = format!("{}_chest", name.strip_suffix("_block").unwrap_or(name));
        let chest = self.w.data.states.default_state(&name)?;
        Some(
            self.w
                .with(chest, "facing", self.w.prop(self.state, "facing")),
        )
    }
}

impl Builds for VanillaBlocks {
    fn build(&self, view: &dyn BlockView, pos: Pos, head: u32) -> Option<Reaction> {
        let w = self.world(view);
        let head = Head {
            w,
            pos,
            state: head,
        };
        let name = w.name(head.state);
        let shapes = SHAPES.iter().filter(|s| s.heads.contains(&name));
        for shape in shapes.clone() {
            if let Some(laid) = head.find(shape, false) {
                return Some(head.wake(shape, laid));
            }
        }
        // A dispenser sets a skull on a body that still lacks the other two.
        let lacks = w.get(pos) != head.state && SKULLS.contains(&name);
        let body = shapes
            .filter(|_| lacks)
            .any(|s| head.find(s, true).is_some());
        body.then(|| Reaction {
            blocks: vec![(pos, head.state)],
            ..Reaction::default()
        })
    }
}
