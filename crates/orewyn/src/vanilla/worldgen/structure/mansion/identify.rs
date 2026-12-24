//! `identifyRooms`: groups the room cells into rooms and picks their doors.

use super::grid::{
    CORRIDOR, DOOR_FLAG, Grid, ORIGIN_FLAG, ROOM, ROOM_1X1, ROOM_1X2, ROOM_2X2, SIZE,
};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// The corners and size flag of the room that starts at `(x, y)`.
fn room_at(from: &Grid, rooms: &Grid, (x, y): (i32, i32)) -> ((i32, i32), (i32, i32), i32) {
    let free =
        |dx: i32, dy: i32| rooms.get(x + dx, y + dy) == 0 && from.get(x + dx, y + dy) == ROOM;
    for (dx, dy) in [(1, 1), (-1, 1), (-1, -1)] {
        if free(dx, 0) && free(0, dy) && free(dx, dy) {
            let low = (x.min(x + dx), y.min(y + dy));
            return (low, (low.0 + 1, low.1 + 1), ROOM_2X2);
        }
    }
    for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
        if free(dx, dy) {
            let low = (x.min(x + dx), y.min(y + dy));
            let high = (x.max(x + dx), y.max(y + dy));
            return (low, high, ROOM_1X2);
        }
    }
    ((x, y), (x, y), ROOM_1X1)
}

/// The cell of the room `low..=high` that gets its door, next to a corridor if any is.
fn door_of(
    from: &Grid,
    random: &mut LegacyRandom,
    low: (i32, i32),
    high: (i32, i32),
) -> ((i32, i32), i32) {
    let mut x = if random.next_boolean() { low.0 } else { high.0 };
    let mut y = if random.next_boolean() { low.1 } else { high.1 };
    let other_x = |x: i32| if x == low.0 { high.0 } else { low.0 };
    let other_y = |y: i32| if y == low.1 { high.1 } else { low.1 };
    if from.edges_to(x, y, CORRIDOR) {
        return ((x, y), DOOR_FLAG);
    }
    (x, y) = (other_x(x), other_y(y));
    if from.edges_to(x, y, CORRIDOR) {
        return ((x, y), DOOR_FLAG);
    }
    y = other_y(y);
    if from.edges_to(x, y, CORRIDOR) {
        return ((x, y), DOOR_FLAG);
    }
    (x, y) = (other_x(x), other_y(y));
    if from.edges_to(x, y, CORRIDOR) {
        return ((x, y), DOOR_FLAG);
    }
    (low, 0)
}

pub(super) fn identify_rooms(from: &Grid, rooms: &mut Grid, random: &mut LegacyRandom) {
    let mut cells: Vec<(i32, i32)> = (0..SIZE)
        .flat_map(|y| (0..SIZE).map(move |x| (x, y)))
        .filter(|&(x, y)| from.get(x, y) == ROOM)
        .collect();
    random.shuffle(&mut cells);
    let mut id = 10;
    for (x, y) in cells {
        if rooms.get(x, y) != 0 {
            continue;
        }
        let (low, high, kind) = room_at(from, rooms, (x, y));
        let (door, door_flag) = door_of(from, random, low, high);
        for ry in low.1..=high.1 {
            for rx in low.0..=high.0 {
                let origin = if (rx, ry) == door {
                    ORIGIN_FLAG | door_flag
                } else {
                    0
                };
                rooms.set(rx, ry, origin | kind | id);
            }
        }
        id += 1;
    }
}
