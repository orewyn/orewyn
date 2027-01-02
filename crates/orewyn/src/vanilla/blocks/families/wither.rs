//! The wither, built of blocks. Golems are built by a plugin.
//!
//! `ponytail:` the pattern leaves the core with orewyn/fallow#309.

use orewyn_shared::world::behaviour::{BlockView, Builds, Pos, Side};
use orewyn_shared::world::ticks::Reaction;

use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::{VanillaBlocks, sounds};
use crate::vanilla::worldgen::features::State;

const SKULLS: &[&str] = &[
    "minecraft:wither_skeleton_skull",
    "minecraft:wither_skeleton_wall_skull",
];

/// Vanilla's `BlockPattern` of the wither: rows from the top, where `^` is a head, `#` a block
/// of the body, `~` air and a space anything.
const ROWS: [&str; 3] = ["^^^", "###", "~#~"];

/// The column and row where the wither appears, and how far above that block's floor.
const FEET: (i32, i32, f64) = (1, 2, 0.55);

/// Upright first, then every other way up that vanilla finds.
const SIDES: [Side; 6] = [
    Side::Up,
    Side::Down,
    Side::North,
    Side::South,
    Side::West,
    Side::East,
];

/// The pattern laid into the world: its top left corner and the ways its columns and rows go.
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

/// The cells of the pattern: column, row and what belongs there.
fn cells() -> impl Iterator<Item = (i32, i32, char)> {
    (0..).zip(ROWS).flat_map(|(y, row)| {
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

    /// Where the pattern lies with this head in its top row. `any_head` takes whatever is
    /// where the heads go.
    fn find(&self, any_head: bool) -> Option<Laid> {
        let fits = |laid: Laid| {
            cells().all(|(x, y, c)| {
                let state = self.at(laid.cell(x, y));
                match c {
                    '^' => any_head || SKULLS.contains(&self.w.name(state)),
                    '#' => self.w.tagged(state, "wither_summon_base_blocks"),
                    '~' => self.w.tagged(state, "air"),
                    _ => true,
                }
            })
        };
        let heads = cells().filter(|&(_, _, c)| c == '^');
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

    /// The blocks of the pattern go and the wither appears.
    fn wake(&self, laid: Laid) -> Reaction {
        let mut reaction = Reaction::default();
        for (x, y, _) in cells() {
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
            reaction.blocks.push((pos, self.w.data.air));
        }
        let (x, y, above) = FEET;
        let [px, py, pz] = laid.cell(x, y).map(f64::from);
        // The wither turns by the axis that its pattern does not span.
        let spans_x = [laid.right, laid.up]
            .iter()
            .any(|s| matches!(s, Side::West | Side::East));
        let yaw = if spans_x { 90.0 } else { 0.0 };
        let feet = [px + 0.5, py + above, pz + 0.5];
        reaction.spawns.push(("wither", feet.into(), yaw));
        reaction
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
        if !SKULLS.contains(&w.name(head.state)) {
            return None;
        }
        if let Some(laid) = head.find(false) {
            return Some(head.wake(laid));
        }
        // A dispenser sets a skull on a body that still lacks the other two.
        let body = w.get(pos) != head.state && head.find(true).is_some();
        body.then(|| Reaction {
            blocks: vec![(pos, head.state)],
            ..Reaction::default()
        })
    }
}
