//! "Lanternfall": four team islands around a lantern tower, high above the void. The map is
//! original and built from fills, so it ships inside the plugin.

use orewyn::satchel::blueprint::Blueprint;
use orewyn::satchel::geom::BlockPos;

/// One team: its name, chat colour, wool, and the direction of its island from the tower.
pub struct TeamSpec {
    pub name: &'static str,
    pub color: &'static str,
    pub wool: &'static str,
    concrete: &'static str,
    /// The bed's foot and head.
    pub bed_blocks: [&'static str; 2],
    /// A unit step along x or z.
    dir: [i32; 2],
}

macro_rules! team {
    ($name:literal, $color:literal, $dye:literal, $dir:expr, $facing:literal) => {
        TeamSpec {
            name: $name,
            color: $color,
            wool: concat!("minecraft:", $dye, "_wool"),
            concrete: concat!("minecraft:", $dye, "_concrete"),
            bed_blocks: [
                concat!(
                    "minecraft:",
                    $dye,
                    "_bed[facing=",
                    $facing,
                    ",occupied=false,part=foot]"
                ),
                concat!(
                    "minecraft:",
                    $dye,
                    "_bed[facing=",
                    $facing,
                    ",occupied=false,part=head]"
                ),
            ],
            dir: $dir,
        }
    };
}

/// The teams, in the order that players fill them.
pub const TEAMS: [TeamSpec; 4] = [
    team!("Ember", "red", "red", [1, 0], "east"),
    team!("Tide", "aqua", "cyan", [-1, 0], "west"),
    team!("Moss", "green", "green", [0, 1], "south"),
    team!("Dusk", "light_purple", "purple", [0, -1], "north"),
];

/// The y of the islands' top blocks.
pub const GROUND: i32 = 64;
/// Below this, a player has fallen out of the world.
pub const VOID: f64 = 40.0;
/// Blocks are placed only this far from the tower, along x and z.
pub const LIMIT: i32 = 40;
/// The highest y a block is placed at.
pub const CEILING: i32 = 80;
/// Where players wait for a match.
pub const WAITING: [i32; 3] = [0, 91, 0];
/// The middle of the crystal spring.
pub const CENTRE: [i32; 3] = [0, GROUND + 1, 0];

const DISTANCE: i32 = 28;

impl TeamSpec {
    /// The block `out` steps beyond the island's middle and `side` steps to its right.
    const fn at(&self, out: i32, side: i32, up: i32) -> [i32; 3] {
        let [dx, dz] = self.dir;
        let r = DISTANCE + out;
        [dx * r - dz * side, GROUND + up, dz * r + dx * side]
    }

    pub const fn spawn(&self) -> [i32; 3] {
        self.at(0, 0, 1)
    }

    /// The bed's foot and head.
    pub const fn bed(&self) -> [[i32; 3]; 2] {
        [self.at(-4, 0, 1), self.at(-3, 0, 1)]
    }

    pub const fn forge(&self) -> [i32; 3] {
        self.at(4, 0, 1)
    }

    pub const fn shop(&self) -> [i32; 3] {
        self.at(1, 4, 1)
    }
}

fn pos([x, y, z]: [i32; 3]) -> BlockPos {
    BlockPos::new(x, y, z)
}

/// A round island: `top` over dirt that narrows downwards.
fn island(map: &mut Blueprint, [cx, cz]: [i32; 2], radius: i32, top: &'static str) {
    for depth in 0..4 {
        let r = radius - depth * 2 + i32::from(depth > 0);
        let block = if depth == 0 { top } else { "minecraft:dirt" };
        for x in -r..=r {
            let z = (r * r + r - x * x).isqrt();
            let y = GROUND - depth;
            map.fill(pos([cx + x, y, cz - z]), pos([cx + x, y, cz + z]), block);
        }
    }
}

fn team_island(map: &mut Blueprint, team: &TeamSpec) {
    let [x, _, z] = team.spawn();
    island(map, [x, z], 6, "minecraft:grass_block[snowy=false]");
    map.fill(
        pos(team.at(-1, -1, 0)),
        pos(team.at(1, 1, 0)),
        team.concrete,
    );
    map.set(pos(team.at(4, 0, 0)), "minecraft:iron_block");
    map.set(pos(team.shop()), "minecraft:smithing_table");
    for side in [-2, 2] {
        map.set(
            pos(team.at(5, side, 1)),
            "minecraft:lantern[hanging=false,waterlogged=false]",
        );
    }
    let [foot, head] = team.bed();
    map.set(pos(foot), team.bed_blocks[0]);
    map.set(pos(head), team.bed_blocks[1]);
}

/// The whole map.
pub fn blueprint() -> Blueprint {
    let mut map = Blueprint::new();
    island(&mut map, [0, 0], 9, "minecraft:moss_block");
    // The lantern tower, with the crystals around its foot.
    map.fill(
        pos([-1, GROUND + 1, -1]),
        pos([1, GROUND + 1, 1]),
        "minecraft:amethyst_block",
    );
    map.fill(
        pos([0, GROUND + 2, 0]),
        pos([0, GROUND + 9, 0]),
        "minecraft:stone_bricks",
    );
    map.set(pos([0, GROUND + 10, 0]), "minecraft:sea_lantern");
    for team in &TEAMS {
        team_island(&mut map, team);
    }
    // The waiting deck.
    map.fill(
        pos([-4, 90, -4]),
        pos([4, 90, 4]),
        "minecraft:white_stained_glass",
    );
    map
}
