//! Vanilla's `SpongeBlock` and `WetSpongeBlock`: a sponge next to water takes up the water
//! around it, and a wet sponge dries in the Nether.

use std::collections::{BTreeSet, VecDeque};

use orewyn_shared::world::behaviour::{Pos, Side};

use super::{Fluid, Kind, shape};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

/// How many blocks away a sponge still takes water.
const DEPTH: u32 = 6;
/// The most blocks that a sponge takes up, itself included.
const COUNT: u32 = 65;
/// The sides in the order of vanilla's `Direction` enum.
const ALL: [Side; 6] = [
    Side::Down,
    Side::Up,
    Side::North,
    Side::South,
    Side::West,
    Side::East,
];

/// What the block at `pos` becomes after it was placed there, or after a change next to it,
/// and what it takes with it, if it is a sponge of either kind.
pub(crate) fn changed(w: &World<'_>, pos: Pos, state: State, placed: bool) -> Vec<(Pos, State)> {
    let block = |name: &str| w.data.states.default_state(name);
    match w.name(state) {
        "minecraft:sponge" => {
            let mut sponge = Absorbing {
                w: *w,
                at: pos,
                taken: Vec::new(),
                gone: BTreeSet::new(),
            };
            if sponge.search(placed)
                && let Some(wet) = block("minecraft:wet_sponge")
            {
                sponge.taken.push((pos, wet));
            }
            sponge.taken
        }
        "minecraft:wet_sponge" if w.view.ultrawarm() => block("minecraft:sponge")
            .map(|dry| (pos, dry))
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}

/// A sponge at work.
struct Absorbing<'a> {
    w: World<'a>,
    at: Pos,
    /// What is left of each block that lost its water, in order.
    taken: Vec<(Pos, State)>,
    gone: BTreeSet<Pos>,
}

impl Absorbing<'_> {
    /// Vanilla's `removeWaterBreadthFirstSearch`. Returns whether it took any water.
    ///
    /// A sponge that was just placed is told of the first water that it takes beside itself,
    /// and searches once more from the start before the first search goes on: `nests`.
    fn search(&mut self, mut nests: bool) -> bool {
        let mut queue = VecDeque::from([(self.at, 0)]);
        let mut seen = BTreeSet::new();
        let (mut count, mut inner) = (0, false);
        while let Some((pos, depth)) = queue.pop_front() {
            if !seen.insert(pos) {
                continue;
            }
            if pos != self.at {
                let Some(left) =
                    drained(&self.w, self.w.get(pos)).filter(|_| self.gone.insert(pos))
                else {
                    continue;
                };
                self.taken.push((pos, left));
                if nests && ALL.iter().any(|side| side.from(self.at) == pos) {
                    inner = self.search(false);
                    nests = !inner;
                }
            }
            count += 1;
            if count >= COUNT {
                break;
            }
            if depth < DEPTH {
                queue.extend(ALL.iter().map(|side| (side.from(pos), depth + 1)));
            }
        }
        inner || count > 1
    }
}

/// What is left of a block with water once a sponge takes the water.
// ponytail: kelp and seagrass drop nothing until there are items on the ground.
fn drained(w: &World<'_>, state: State) -> Option<State> {
    Fluid::of(w, state).filter(|f| f.kind == Kind::Water)?;
    let plant = [
        "KelpBlock",
        "KelpPlantBlock",
        "SeagrassBlock",
        "TallSeagrassBlock",
    ]
    .iter()
    .any(|class| w.is(state, class));
    if plant || w.is(state, "LiquidBlock") || w.name(state) == "minecraft:bubble_column" {
        return Some(w.data.air);
    }
    shape::waterloggable(w, state).then(|| w.with(state, "waterlogged", "false"))
}
