//! The wall, the seats behind it, the gates through it and the balcony.

use orewyn::satchel::blueprint::Blueprint;
use orewyn::satchel::geom::BlockPos;

use super::ground::OUTER;
use super::{FLOOR_Y, LOBBY, scatter, within};

const WALL_INNER: i32 = 18;
const WALL_OUTER: i32 = 20;

fn columns(inner: i32, outer: i32) -> impl Iterator<Item = (i32, i32)> {
    (-outer..=outer)
        .flat_map(move |x| (-outer..=outer).map(move |z| (x, z)))
        .filter(move |&(x, z)| within(x, z, outer) && !within(x, z, inner))
}

fn weathered(x: i32, y: i32, z: i32) -> &'static str {
    match scatter(x, y, z) {
        0..15 => "minecraft:cracked_stone_bricks",
        15..30 => "minecraft:mossy_stone_bricks",
        _ => "minecraft:stone_bricks",
    }
}

/// Five blocks high, with broken battlements on top.
pub(super) fn wall(b: &mut Blueprint) {
    for (x, z) in columns(WALL_INNER, WALL_OUTER) {
        let top = FLOOR_Y + 5 + i32::from(scatter(x, 0, z) < 40);
        for y in FLOOR_Y + 1..=top {
            b.set(BlockPos::new(x, y, z), weathered(x, y, z));
        }
    }
}

/// Three tiers that climb away from the wall.
pub(super) fn seats(b: &mut Blueprint) {
    for tier in 1..=OUTER - WALL_OUTER {
        let radius = WALL_OUTER + tier;
        for (x, z) in columns(radius - 1, radius) {
            let top = FLOOR_Y + 5 + tier;
            b.fill(
                BlockPos::new(x, FLOOR_Y + 1, z),
                BlockPos::new(x, top, z),
                "minecraft:sandstone",
            );
            b.set(BlockPos::new(x, top, z), "minecraft:smooth_sandstone");
        }
    }
}

/// Iron bars joined along x, for the north and south walls.
const BARS_ALONG_X: &str =
    "minecraft:iron_bars[east=true,north=false,south=false,waterlogged=false,west=true]";
/// Iron bars joined along z, for the east and west walls.
const BARS_ALONG_Z: &str =
    "minecraft:iron_bars[east=false,north=true,south=true,waterlogged=false,west=false]";

/// An alcove of three by three blocks in the wall at each compass point,
/// barred at the back, under a dark arch.
pub(super) fn gates(b: &mut Blueprint) {
    // The direction outwards, and the direction along the wall.
    let sides: [((i32, i32), (i32, i32), &str); 4] = [
        ((0, -1), (1, 0), BARS_ALONG_X),
        ((1, 0), (0, 1), BARS_ALONG_Z),
        ((0, 1), (1, 0), BARS_ALONG_X),
        ((-1, 0), (0, 1), BARS_ALONG_Z),
    ];
    for ((ox, oz), (ax, az), bars) in sides {
        let at = |out: i32, along: i32, y: i32| {
            BlockPos::new(ox * out + ax * along, FLOOR_Y + y, oz * out + az * along)
        };
        let arch = "minecraft:deepslate_bricks";
        b.fill(at(WALL_INNER, -2, 1), at(WALL_OUTER, 2, 4), arch);
        let inside = at(WALL_OUTER - 1, 1, 3);
        b.fill(at(WALL_INNER, -1, 1), inside, "minecraft:air");
        b.fill(at(WALL_OUTER, -1, 1), at(WALL_OUTER, 1, 3), bars);
        b.set(at(WALL_INNER, 0, 5), "minecraft:soul_lantern");
    }
}

/// The platform above the south seats where players wait, with a rail on the
/// arena side.
pub(super) fn balcony(b: &mut Blueprint) {
    let [x, y, z] = LOBBY;
    let under = |dx, dz| BlockPos::new(x + dx, y - 1, z + dz);
    b.fill(under(-5, -2), under(5, 1), "minecraft:dark_oak_planks");
    b.fill(
        BlockPos::new(x - 5, y, z - 2),
        BlockPos::new(x + 5, y, z - 2),
        "minecraft:sandstone_wall[east=low,north=none,south=none,up=true,waterlogged=false,west=low]",
    );
    b.fill(
        BlockPos::new(x - 5, y, z - 1),
        BlockPos::new(x + 5, y + 2, z + 1),
        "minecraft:air",
    );
}
