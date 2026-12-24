//! The rows of the placement table.

use orewyn_shared::world::behaviour::{Pos, Side};

/// One row: the world, the item, the clicked block and face, the cursor height, the yaw and what
/// is placed, the first block first. No states means refused.
pub struct Case {
    pub world: &'static [(Pos, &'static str)],
    pub item: &'static str,
    pub against: Pos,
    pub face: Side,
    pub height: f32,
    pub yaw: f32,
    pub placed: &'static [(Pos, &'static str)],
}

/// A click on top of the floor at the origin, looking south.
const FLOOR: Case = Case {
    world: &[],
    item: "",
    against: [0, 63, 0],
    face: Side::Up,
    height: 1.0,
    yaw: 0.0,
    placed: &[],
};

pub const AT: Pos = [0, 64, 0];
const NORTH: Pos = [0, 64, -1];

pub const CASES: &[Case] = &[
    Case {
        item: "stone",
        placed: &[(AT, "stone")],
        ..FLOOR
    },
    Case {
        item: "oak_log",
        face: Side::East,
        against: [-1, 64, 0],
        world: &[([-1, 64, 0], "stone")],
        placed: &[(AT, "oak_log[axis=x]")],
        ..FLOOR
    },
    Case {
        item: "oak_stairs",
        placed: &[(AT, "oak_stairs[facing=south,half=bottom,shape=straight]")],
        ..FLOOR
    },
    // Stairs behind that turn the other way make a corner.
    Case {
        item: "oak_stairs",
        world: &[([0, 64, 1], "oak_stairs[facing=east]")],
        placed: &[(AT, "oak_stairs[facing=south,half=bottom,shape=outer_left]")],
        ..FLOOR
    },
    Case {
        item: "oak_slab",
        placed: &[(AT, "oak_slab[type=bottom]")],
        ..FLOOR
    },
    Case {
        item: "oak_slab",
        world: &[(AT, "oak_slab[type=bottom]")],
        against: AT,
        height: 0.5,
        placed: &[(AT, "oak_slab[type=double]")],
        ..FLOOR
    },
    Case {
        item: "oak_door",
        placed: &[
            (AT, "oak_door[facing=south,half=lower,hinge=left]"),
            ([0, 65, 0], "oak_door[facing=south,half=upper,hinge=left]"),
        ],
        ..FLOOR
    },
    // A second door mirrors the first: its hinge goes away from it.
    Case {
        item: "oak_door",
        world: &[([1, 64, 0], "oak_door[facing=south,half=lower]")],
        placed: &[
            (AT, "oak_door[facing=south,half=lower,hinge=right]"),
            ([0, 65, 0], "oak_door[facing=south,half=upper,hinge=right]"),
        ],
        ..FLOOR
    },
    Case {
        item: "torch",
        placed: &[(AT, "torch")],
        ..FLOOR
    },
    Case {
        item: "torch",
        world: &[(NORTH, "stone")],
        against: NORTH,
        face: Side::South,
        height: 0.5,
        placed: &[(AT, "wall_torch[facing=south]")],
        ..FLOOR
    },
    // Nothing to stand on.
    Case {
        item: "torch",
        world: &[(AT, "torch")],
        against: AT,
        ..FLOOR
    },
    Case {
        item: "oak_fence",
        world: &[
            (NORTH, "stone"),
            ([1, 64, 0], "oak_fence"),
            ([-1, 64, 0], "nether_brick_fence"),
        ],
        placed: &[(AT, "oak_fence[north=true,east=true]")],
        ..FLOOR
    },
    Case {
        item: "cobblestone_wall",
        world: &[(NORTH, "stone"), ([0, 64, 1], "stone")],
        placed: &[(AT, "cobblestone_wall[north=low,south=low,up=false]")],
        ..FLOOR
    },
    Case {
        item: "glass_pane",
        world: &[([1, 64, 0], "stone")],
        placed: &[(AT, "glass_pane[east=true]")],
        ..FLOOR
    },
    Case {
        item: "red_bed",
        placed: &[
            (AT, "red_bed[facing=south,part=foot]"),
            ([0, 64, 1], "red_bed[facing=south,part=head]"),
        ],
        ..FLOOR
    },
    Case {
        item: "sunflower",
        world: &[([0, 63, 0], "grass_block")],
        placed: &[
            (AT, "sunflower[half=lower]"),
            ([0, 65, 0], "sunflower[half=upper]"),
        ],
        ..FLOOR
    },
    Case {
        item: "poppy",
        placed: &[],
        ..FLOOR
    },
    Case {
        item: "stone_button",
        placed: &[(AT, "stone_button[face=floor,facing=south]")],
        world: &[],
        ..FLOOR
    },
    Case {
        item: "ladder",
        world: &[(NORTH, "stone")],
        against: NORTH,
        face: Side::South,
        placed: &[(AT, "ladder[facing=south]")],
        ..FLOOR
    },
    Case {
        item: "chest",
        placed: &[(AT, "chest[facing=north]")],
        ..FLOOR
    },
    Case {
        item: "oak_leaves",
        world: &[(AT, "water")],
        against: [0, 63, 0],
        placed: &[(AT, "oak_leaves[persistent=true,waterlogged=true]")],
        ..FLOOR
    },
    Case {
        item: "snow",
        world: &[(AT, "snow[layers=2]")],
        against: AT,
        placed: &[(AT, "snow[layers=3]")],
        ..FLOOR
    },
    // A chest faces the player and joins the chest beside it.
    Case {
        item: "chest",
        placed: &[(AT, "chest[facing=north,type=single]")],
        ..FLOOR
    },
    Case {
        world: &[([1, 64, 0], "chest[facing=north,type=single]")],
        item: "chest",
        placed: &[(AT, "chest[facing=north,type=left]")],
        ..FLOOR
    },
    Case {
        world: &[([-1, 64, 0], "chest[facing=north,type=single]")],
        item: "chest",
        placed: &[(AT, "chest[facing=north,type=right]")],
        ..FLOOR
    },
    Case {
        item: "furnace",
        placed: &[(AT, "furnace[facing=north]")],
        ..FLOOR
    },
];
