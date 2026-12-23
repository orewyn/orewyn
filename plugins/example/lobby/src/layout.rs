//! Where things are on the island. The generator builds here and the lobby plays here, so
//! both read these constants.

use orewyn::satchel::geom::{BlockPos, Vec3};

/// The top block of the island; players stand one above.
pub const DECK: i32 = 100;
/// The radius of the island.
pub const RADIUS: i32 = 34;

/// Where a player arrives (the world's `spawn` in the config).
pub const SPAWN: [f64; 3] = [0.5, 101.0, 0.5];
/// Below this height a player has fallen off.
pub const FALL_LINE: f64 = 70.0;

/// The base of the clock tower, north of the plaza.
pub const TOWER: BlockPos = BlockPos::new(0, DECK + 1, -22);
/// The centre of the copper boiler, south-west.
pub const BOILER: BlockPos = BlockPos::new(-17, DECK + 4, 15);
/// The bases of the two chimneys on the boiler house, south-east, with their heights.
pub const CHIMNEYS: [(BlockPos, u32); 2] = [
    (BlockPos::new(20, DECK + 1, 19), 15),
    (BlockPos::new(25, DECK + 1, 10), 19),
];
/// The hub of the great gear on the workshop, north-east.
pub const GEAR: BlockPos = BlockPos::new(17, DECK + 9, -13);
/// The centre of the airship's envelope, moored west.
pub const BALLOON: BlockPos = BlockPos::new(-53, DECK + 19, 0);

/// The top of the greeting on the floating billboard south of the island, at its middle. A
/// player on the plaza reads it facing south.
pub const GREETING: BlockPos = BlockPos::new(0, DECK + 15, 46);
/// The most blocks a greeting is wide.
pub const GREETING_WIDTH: i32 = 54;

/// The top left of the departure clock as a player on the island reads it, facing east. The
/// clock is `CLOCK_WIDTH` blocks wide towards north and 8 tall.
pub const CLOCK: BlockPos = BlockPos::new(-29, DECK + 12, 8);
/// Two characters of satchel's fixed 8 by 8 font.
pub const CLOCK_WIDTH: i32 = 16;

/// Right-click for the departures menu.
pub const BOARD: BlockPos = BlockPos::new(4, DECK + 1, -5);
/// Right-click to sound the town bell.
pub const BELL: BlockPos = BlockPos::new(-4, DECK + 1, -5);
/// Right-click to join the arena list.
pub const BOARDING_LAMP: BlockPos = BlockPos::new(-28, DECK + 2, 3);

/// The staff and where each stands: by the departures board, at the foot of the
/// clock tower and at the airship dock.
pub const STAFF: [(&str, Vec3); 3] = [
    ("Porter", Vec3::new(5.5, 101.0, -4.5)),
    ("Clockkeeper", Vec3::new(2.5, 101.0, -12.5)),
    ("Dockmaster", Vec3::new(-28.5, 101.0, 5.5)),
];

/// The point a player stands on to look at each sight, and the yaw that faces it.
pub const STOPS: [(&str, &str, Vec3, f32); 4] = [
    ("clock", "Clock tower", Vec3::new(0.5, 101.0, -11.5), 180.0),
    (
        "cauldron",
        "Boiler works",
        Vec3::new(-8.5, 101.0, 13.5),
        90.0,
    ),
    (
        "spyglass",
        "Airship deck",
        Vec3::new(-38.5, 101.0, 0.5),
        90.0,
    ),
    (
        "compass",
        "Plaza",
        Vec3::new(SPAWN[0], SPAWN[1], SPAWN[2]),
        0.0,
    ),
];
