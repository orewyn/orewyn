//! `MansionGrid`: which cells of the floor plan are corridors and rooms.

use super::super::geom::Direction;
use super::identify::identify_rooms;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

pub(super) const SIZE: i32 = 11;
pub(super) const CORRIDOR: i32 = 1;
pub(super) const ROOM: i32 = 2;
pub(super) const START_ROOM: i32 = 3;
const TEST_ROOM: i32 = 4;
pub(super) const BLOCKED: i32 = 5;
pub(super) const ROOM_1X1: i32 = 0x1_0000;
pub(super) const ROOM_1X2: i32 = 0x2_0000;
pub(super) const ROOM_2X2: i32 = 0x4_0000;
pub(super) const ORIGIN_FLAG: i32 = 0x10_0000;
pub(super) const DOOR_FLAG: i32 = 0x20_0000;
pub(super) const STAIRS_FLAG: i32 = 0x40_0000;
pub(super) const CORRIDOR_FLAG: i32 = 0x80_0000;
pub(super) const TYPE_MASK: i32 = 0xF_0000;
pub(super) const ID_MASK: i32 = 0xFFFF;
/// The cell of the entrance.
pub(super) const ENTRANCE: (i32, i32) = (7, 4);

/// `Direction.Plane.HORIZONTAL`.
pub(super) const HORIZONTAL: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];

/// `SimpleGrid`: cells by `(x, y)`, where y runs along Z in the world.
pub(super) struct Grid([[i32; SIZE as usize]; SIZE as usize]);

impl Grid {
    fn new() -> Self {
        Self([[0; SIZE as usize]; SIZE as usize])
    }

    fn index(x: i32, y: i32) -> Option<(usize, usize)> {
        ((0..SIZE).contains(&x) && (0..SIZE).contains(&y)).then(|| (java::index(x), java::index(y)))
    }

    /// The cell; blocked outside the grid.
    pub(super) fn get(&self, x: i32, y: i32) -> i32 {
        Self::index(x, y).map_or(BLOCKED, |(x, y)| self.0[x][y])
    }

    pub(super) fn set(&mut self, x: i32, y: i32, value: i32) {
        if let Some((x, y)) = Self::index(x, y) {
            self.0[x][y] = value;
        }
    }

    pub(super) fn fill(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), value: i32) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set(x, y, value);
            }
        }
    }

    fn set_if(&mut self, x: i32, y: i32, was: i32, value: i32) {
        if self.get(x, y) == was {
            self.set(x, y, value);
        }
    }

    pub(super) fn edges_to(&self, x: i32, y: i32, value: i32) -> bool {
        [(-1, 0), (1, 0), (0, 1), (0, -1)]
            .iter()
            .any(|(dx, dy)| self.get(x + dx, y + dy) == value)
    }

    /// `isHouse`.
    pub(super) fn is_house(&self, x: i32, y: i32) -> bool {
        (CORRIDOR..=TEST_ROOM).contains(&self.get(x, y))
    }
}

/// `x + direction.getStepX()`, `y + direction.getStepZ()`, `by` times.
pub(super) fn step((x, y): (i32, i32), direction: Direction, by: i32) -> (i32, i32) {
    let [dx, _, dz] = direction.step();
    (x + dx * by, y + dz * by)
}

pub(super) fn recursive_corridor(
    grid: &mut Grid,
    random: &mut LegacyRandom,
    at: (i32, i32),
    heading: Direction,
    depth: i32,
) {
    if depth <= 0 {
        return;
    }
    grid.set(at.0, at.1, CORRIDOR);
    let ahead = step(at, heading, 1);
    grid.set_if(ahead.0, ahead.1, 0, CORRIDOR);
    for _ in 0..8 {
        // `Direction.from2DDataValue`.
        let next = [
            Direction::South,
            Direction::West,
            Direction::North,
            Direction::East,
        ][java::index(random.next_int_bounded(4))];
        if next != heading.opposite() && (next != Direction::East || !random.next_boolean()) {
            let (one, two) = (step(ahead, next, 1), step(ahead, next, 2));
            if grid.get(one.0, one.1) == 0 && grid.get(two.0, two.1) == 0 {
                recursive_corridor(grid, random, one, next, depth - 1);
                break;
            }
        }
    }
    let cw = heading.clockwise();
    let ccw = cw.opposite();
    let sides = [
        step(at, cw, 1),
        step(at, ccw, 1),
        step(ahead, cw, 1),
        step(ahead, ccw, 1),
        step(at, heading, 2),
        step(at, cw, 2),
        step(at, ccw, 2),
    ];
    for (x, y) in sides {
        grid.set_if(x, y, 0, ROOM);
    }
}

/// Fills the dents of the outline; whether anything changed.
pub(super) fn clean_edges(grid: &mut Grid) -> bool {
    let mut touched = false;
    for y in 0..SIZE {
        for x in 0..SIZE {
            if grid.get(x, y) != 0 {
                continue;
            }
            let count = |cells: [(i32, i32); 4]| {
                let houses = cells
                    .iter()
                    .filter(|(dx, dy)| grid.is_house(x + dx, y + dy));
                houses.count()
            };
            let direct = count([(1, 0), (-1, 0), (0, 1), (0, -1)]);
            let dent =
                direct >= 3 || (direct == 2 && count([(1, 1), (-1, 1), (1, -1), (-1, -1)]) <= 1);
            if dent {
                grid.set(x, y, ROOM);
                touched = true;
            }
        }
    }
    touched
}

/// The floor plan of a mansion.
pub(super) struct Plan {
    /// The outline and corridors of the two lower floors.
    pub(super) base: Grid,
    pub(super) third: Grid,
    /// The rooms of each floor.
    pub(super) rooms: [Grid; 3],
}

impl Plan {
    pub(super) fn new(random: &mut LegacyRandom) -> Self {
        let (ex, ey) = ENTRANCE;
        let mut base = Grid::new();
        base.fill((ex, ey), (ex + 1, ey + 1), START_ROOM);
        base.fill((ex - 1, ey), (ex - 1, ey + 1), ROOM);
        base.fill((ex + 2, ey - 2), (ex + 3, ey + 3), BLOCKED);
        base.fill((ex + 1, ey - 2), (ex + 1, ey - 1), CORRIDOR);
        base.fill((ex + 1, ey + 2), (ex + 1, ey + 3), CORRIDOR);
        base.set(ex - 1, ey - 1, CORRIDOR);
        base.set(ex - 1, ey + 2, CORRIDOR);
        base.fill((0, 0), (11, 1), BLOCKED);
        base.fill((0, 9), (11, 11), BLOCKED);
        for (at, depth) in [
            ((ex, ey - 2), 6),
            ((ex, ey + 3), 6),
            ((ex - 2, ey - 1), 3),
            ((ex - 2, ey + 2), 3),
        ] {
            recursive_corridor(&mut base, random, at, Direction::West, depth);
        }
        while clean_edges(&mut base) {}
        let mut rooms = [Grid::new(), Grid::new(), Grid::new()];
        identify_rooms(&base, &mut rooms[0], random);
        identify_rooms(&base, &mut rooms[1], random);
        for floor in &mut rooms[..2] {
            floor.fill((ex + 1, ey), (ex + 1, ey + 1), CORRIDOR_FLAG);
        }
        let mut plan = Self {
            base,
            third: Grid::new(),
            rooms,
        };
        plan.third_floor(random);
        identify_rooms(&plan.third, &mut plan.rooms[2], random);
        plan
    }

    /// Whether the room of `floor` at the cell is the room `id`.
    pub(super) fn is_room(&self, (x, y): (i32, i32), floor: usize, id: i32) -> bool {
        (self.rooms[floor].get(x, y) & ID_MASK) == id
    }

    /// `get1x2RoomDirection`.
    pub(super) fn half_of(&self, at: (i32, i32), floor: usize, id: i32) -> Option<Direction> {
        HORIZONTAL
            .into_iter()
            .find(|&d| self.is_room(step(at, d, 1), floor, id))
    }
}

#[cfg(test)]
mod tests;
