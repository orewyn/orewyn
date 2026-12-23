//! The water: a stream that drops down the mountain's layers, a lake on the eastern ledge,
//! and the falls where they run off the island.

use super::super::canvas::Canvas;
use super::shape::{self, noise};

const SOURCE: &str = "minecraft:water[level=0]";
const FALLING: &str = "minecraft:water[level=8]";

/// The lake's middle and radius.
pub const LAKE: (i32, i32, i32) = (46, 4, 7);

/// The west side of the stream at this z; it meanders.
fn stream(z: i32) -> i32 {
    -21 + noise(0, z, 11, 10) * 7 / 256
}

/// Whether a column is in the stream.
fn in_stream(x: i32, z: i32) -> bool {
    (-72..=-30).contains(&z) && (stream(z)..stream(z) + 3).contains(&x)
}

fn in_lake(x: i32, z: i32) -> bool {
    let (cx, cz, r) = LAKE;
    (x - cx) * (x - cx) + (z - cz) * (z - cz) <= r * r
}

/// Whether a column is wet, so that nothing grows there.
pub fn wet(x: i32, z: i32) -> bool {
    in_stream(x, z) || in_lake(x, z)
}

/// Where a fall leaves the island: a column of open air next to the land.
fn fall(x: i32, z: i32) -> Option<i32> {
    let off_lake = (LAKE.1 - 1..=LAKE.1 + 1).contains(&z) && x > LAKE.0;
    (off_lake && shape::inland(x, z) <= 0 && shape::inland(x - 1, z) > 0)
        .then(|| shape::top(x - 1, z) - 1)
}

/// Draws the water of one column on top of the ground.
pub fn paint(canvas: &mut Canvas<'_>, x: i32, z: i32, ground: bool) {
    if !ground {
        if let Some(from) = fall(x, z) {
            for y in from - 34..=from {
                canvas.set(x, y, z, FALLING);
            }
        }
        return;
    }
    let top = shape::top(x, z);
    if in_stream(x, z) {
        canvas.set(x, top, z, SOURCE);
        // Against a cliff, the water falls from the ledge above.
        for y in top + 1..=shape::top(x, z - 1) {
            canvas.set(x, y, z, FALLING);
        }
    } else if in_lake(x, z) || ((LAKE.1 - 1..=LAKE.1 + 1).contains(&z) && x > LAKE.0) {
        canvas.set(x, top - 1, z, SOURCE);
        canvas.set(x, top, z, "minecraft:air");
    }
}
