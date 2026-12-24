//! The doors of a stronghold and the random stone of its walls.

use crate::vanilla::worldgen::features::State;
use crate::vanilla::worldgen::random::{RandomSource, WorldgenRandom};
use crate::vanilla::worldgen::structure::coded::{BlockSelector, Brush};
use crate::vanilla::worldgen::structure::geom::Pos;

/// `SmallDoorType`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Door {
    #[default]
    Opening,
    Wood,
    Grates,
    Iron,
}

impl Door {
    /// `randomSmallDoor`.
    pub(super) fn draw(random: &mut impl RandomSource) -> Self {
        match random.next_int_bounded(5) {
            2 => Self::Wood,
            3 => Self::Grates,
            4 => Self::Iron,
            _ => Self::Opening,
        }
    }

    /// The name vanilla saves.
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Opening => "OPENING",
            Self::Wood => "WOOD_DOOR",
            Self::Grates => "GRATES",
            Self::Iron => "IRON_DOOR",
        }
    }

    /// `generateSmallDoor` at the local position `foot`.
    pub(super) fn place(self, brush: &mut Brush<'_, '_, '_>, [x, y, z]: Pos) {
        match self {
            Self::Opening => brush.hollow([x, y, z], [x + 2, y + 2, z]),
            Self::Wood => framed(brush, [x, y, z], "minecraft:oak_door"),
            Self::Iron => {
                framed(brush, [x, y, z], "minecraft:iron_door");
                for (facing, dz) in [("north", 1), ("south", -1)] {
                    let button = brush.state("minecraft:stone_button", &[("facing", facing)]);
                    brush.set(button, [x + 2, y + 1, z + dz]);
                }
            }
            Self::Grates => grates(brush, [x, y, z]),
        }
    }
}

/// A door of `name` in a frame of stone bricks.
fn framed(brush: &mut Brush<'_, '_, '_>, [x, y, z]: Pos, name: &str) {
    let brick = brush.state("minecraft:stone_bricks", &[]);
    for [dx, dy] in [[0, 0], [0, 1], [0, 2], [1, 2], [2, 2], [2, 1], [2, 0]] {
        brush.set(brick, [x + dx, y + dy, z]);
    }
    let lower = brush.state(name, &[]);
    let upper = brush.state(name, &[("half", "upper")]);
    brush.set(lower, [x + 1, y, z]);
    brush.set(upper, [x + 1, y + 1, z]);
}

fn grates(brush: &mut Brush<'_, '_, '_>, [x, y, z]: Pos) {
    let air = brush.state("minecraft:cave_air", &[]);
    brush.set(air, [x + 1, y, z]);
    brush.set(air, [x + 1, y + 1, z]);
    let bars = |brush: &Brush<'_, '_, '_>, sides: &[(&str, &str)]| {
        brush.state("minecraft:iron_bars", sides)
    };
    let west = bars(brush, &[("west", "true")]);
    let east = bars(brush, &[("east", "true")]);
    let both = bars(brush, &[("east", "true"), ("west", "true")]);
    for (state, dx, dy) in [
        (west, 0, 0),
        (west, 0, 1),
        (both, 0, 2),
        (both, 1, 2),
        (both, 2, 2),
        (east, 2, 1),
        (east, 2, 0),
    ] {
        brush.set(state, [x + dx, y + dy, z]);
    }
}

/// `SmoothStoneSelector`: cracked, mossy and infested bricks on the walls, air inside.
pub(super) struct SmoothStone {
    cracked: State,
    mossy: State,
    infested: State,
    bricks: State,
    air: State,
}

impl SmoothStone {
    pub(super) fn new(brush: &Brush<'_, '_, '_>) -> Self {
        let state = |name: &str| brush.state(name, &[]);
        Self {
            cracked: state("minecraft:cracked_stone_bricks"),
            mossy: state("minecraft:mossy_stone_bricks"),
            infested: state("minecraft:infested_stone_bricks"),
            bricks: state("minecraft:stone_bricks"),
            air: state("minecraft:cave_air"),
        }
    }
}

impl BlockSelector for SmoothStone {
    fn next(&mut self, random: &mut WorldgenRandom, _: Pos, edge: bool) -> State {
        if !edge {
            return self.air;
        }
        let drawn = random.next_float();
        if drawn < 0.2 {
            self.cracked
        } else if drawn < 0.5 {
            self.mossy
        } else if drawn < 0.55 {
            self.infested
        } else {
            self.bricks
        }
    }
}
