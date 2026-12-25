//! `MansionPiecePlacer.createMansion`: the outer walls, then the floors.

use super::super::geom::{Direction, Pos, Rotation, add};
use super::grid::{self, CORRIDOR, ENTRANCE, Grid, HORIZONTAL, Plan};
use super::{Pieces, go, roof, rooms};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::LegacyRandom;

/// The cell that the entrance leads to.
pub(super) const START: (i32, i32) = (ENTRANCE.0 + 1, ENTRANCE.1 + 1);

/// The position of the cell `(x, y)` on the floor at `origin`.
pub(super) fn cell(origin: Pos, rotation: Rotation, (x, y): (i32, i32)) -> Pos {
    let south = go(origin, rotation, Direction::South, 8 + (y - START.1) * 8);
    go(south, rotation, Direction::East, (x - START.0) * 8)
}

/// Where the next outer wall goes.
#[derive(Clone, Copy)]
struct Cursor {
    position: Pos,
    rotation: Rotation,
    wall: &'static str,
}

impl Cursor {
    fn go(&mut self, direction: Direction, by: i32) {
        self.position = go(self.position, self.rotation, direction, by);
    }

    fn wall(&mut self, pieces: &mut Pieces<'_>) -> Result<(), DataError> {
        let at = go(self.position, self.rotation, Direction::East, 7);
        pieces.add(self.wall, at, self.rotation)?;
        self.go(Direction::South, 8);
        Ok(())
    }

    fn turn(&mut self, pieces: &mut Pieces<'_>) -> Result<(), DataError> {
        self.go(Direction::South, -1);
        pieces.add("wall_corner", self.position, self.rotation)?;
        self.go(Direction::South, -7);
        self.go(Direction::West, -6);
        self.rotation = self.rotation.then(Rotation::Clockwise90);
        Ok(())
    }

    fn inner_turn(&mut self) {
        self.go(Direction::South, 6);
        self.go(Direction::East, 8);
        self.rotation = self.rotation.then(Rotation::Counterclockwise90);
    }

    /// `traverseOuterWalls`: walks the outline from `start` until it is back.
    fn walls(
        &mut self,
        pieces: &mut Pieces<'_>,
        grid: &Grid,
        start: (i32, i32),
        end: (i32, i32),
    ) -> Result<(), DataError> {
        let mut at = start;
        let mut heading = Direction::South;
        loop {
            let ahead = grid::step(at, heading, 1);
            let left = heading.clockwise().opposite();
            let corner = grid::step(ahead, left, 1);
            if !grid.is_house(ahead.0, ahead.1) {
                self.turn(pieces)?;
                heading = heading.clockwise();
                if at != end || heading != Direction::South {
                    self.wall(pieces)?;
                }
            } else if grid.is_house(corner.0, corner.1) {
                self.inner_turn();
                at = ahead;
                heading = left;
            } else {
                at = ahead;
                if at != end || heading != Direction::South {
                    self.wall(pieces)?;
                }
            }
            if at == end && heading == Direction::South {
                return Ok(());
            }
        }
    }
}

/// The outer walls of the three floors.
fn outside(
    pieces: &mut Pieces<'_>,
    plan: &Plan,
    (origin, rotation): (Pos, Rotation),
) -> Result<(), DataError> {
    let entrance = go(origin, rotation, Direction::West, 9);
    pieces.add("entrance", entrance, rotation)?;
    let first = Cursor {
        position: go(origin, rotation, Direction::South, 16),
        rotation,
        wall: "wall_flat",
    };
    let above = |of: Cursor, y: i32| Cursor {
        position: add(of.position, [0, y, 0]),
        wall: "wall_window",
        ..of
    };
    let end = (START.0, ENTRANCE.1);
    let (mut ground, mut second) = (first, above(first, 8));
    ground.walls(pieces, &plan.base, START, end)?;
    second.walls(pieces, &plan.base, START, end)?;
    let first_house = (0..grid::SIZE)
        .flat_map(|y| (0..grid::SIZE).rev().map(move |x| (x, y)))
        .find(|&(x, y)| plan.third.is_house(x, y));
    if let Some((x, y)) = first_house {
        // From where the walk of the ground floor ended.
        let mut third = above(ground, 19);
        third.position = cell(third.position, rotation, (x, y));
        third.wall(pieces)?;
        third.walls(pieces, &plan.third, (x, y), (x, y))?;
    }
    Ok(())
}

/// The floors and carpets of the corridors of a floor.
// complexity: 23, from before the limit (#1446)
fn corridors(
    pieces: &mut Pieces<'_>,
    plan: &Plan,
    floor: usize,
    (origin, rotation): (Pos, Rotation),
) -> Result<(), DataError> {
    let grid = if floor == 2 { &plan.third } else { &plan.base };
    let rooms = &plan.rooms[floor];
    let (south, west) = if floor == 0 {
        ("carpet_south_1", "carpet_west_1")
    } else {
        ("carpet_south_2", "carpet_west_2")
    };
    for y in 0..grid::SIZE {
        for x in 0..grid::SIZE {
            if grid.get(x, y) != CORRIDOR {
                continue;
            }
            let pos = cell(origin, rotation, (x, y));
            pieces.add("corridor_floor", pos, rotation)?;
            let open = |d: Direction| {
                let (x, y) = grid::step((x, y), d, 1);
                grid.get(x, y) == CORRIDOR || (rooms.get(x, y) & grid::CORRIDOR_FLAG) != 0
            };
            let at = |moves: &[(Direction, i32)]| {
                moves.iter().fold(pos, |p, &(d, by)| go(p, rotation, d, by))
            };
            if open(Direction::North) {
                let carpet = add(at(&[(Direction::East, 1)]), [0, 1, 0]);
                pieces.add("carpet_north", carpet, rotation)?;
            }
            if open(Direction::East) {
                let carpet = at(&[(Direction::South, 1), (Direction::East, 5)]);
                pieces.add("carpet_east", add(carpet, [0, 1, 0]), rotation)?;
            }
            if open(Direction::South) {
                let carpet = at(&[(Direction::South, 5), (Direction::West, 1)]);
                pieces.add(south, carpet, rotation)?;
            }
            if open(Direction::West) {
                let carpet = at(&[(Direction::West, 1), (Direction::North, 1)]);
                pieces.add(west, carpet, rotation)?;
            }
        }
    }
    Ok(())
}

pub(super) fn mansion(
    pieces: &mut Pieces<'_>,
    plan: &Plan,
    (origin, rotation): (Pos, Rotation),
    random: &mut LegacyRandom,
) -> Result<(), DataError> {
    outside(pieces, plan, (origin, rotation))?;
    roof::roof(
        pieces,
        add(origin, [0, 16, 0]),
        rotation,
        &plan.base,
        Some(&plan.third),
    )?;
    roof::roof(pieces, add(origin, [0, 27, 0]), rotation, &plan.third, None)?;
    for floor in 0..3 {
        let height = 8 * java::count(floor) + if floor == 2 { 3 } else { 0 };
        let base = add(origin, [0, height, 0]);
        corridors(pieces, plan, floor, (base, rotation))?;
        rooms::floor(pieces, plan, floor, (base, rotation), random)?;
    }
    Ok(())
}

/// Whether any horizontal neighbour is a corridor, for each side in vanilla's order.
pub(super) fn corridor_sides(grid: &Grid, at: (i32, i32)) -> Vec<Direction> {
    HORIZONTAL
        .into_iter()
        .filter(|&d| {
            let (x, y) = grid::step(at, d, 1);
            grid.get(x, y) == CORRIDOR
        })
        .collect()
}
