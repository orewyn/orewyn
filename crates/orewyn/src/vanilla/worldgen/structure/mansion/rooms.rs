//! The walls, doors and furnished rooms of a floor.

use super::super::geom::{Direction, Mirror, Pos, Rotation, add};
use super::grid::{self, CORRIDOR, Plan};
use super::names::{Names, front_layout, side_layout};
use super::place::{cell, corridor_sides};
use super::{Pieces, go};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// Where a door leads out of a room: a side, or nowhere for a secret room.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Door {
    Side(Direction),
    Secret,
}

/// `pos` moved east, then south, in the mansion's turn.
fn at(pos: Pos, rotation: Rotation, east: i32, south: i32) -> Pos {
    let pos = go(pos, rotation, Direction::East, east);
    go(pos, rotation, Direction::South, south)
}

fn one(
    pieces: &mut Pieces<'_>,
    (pos, rotation): (Pos, Rotation),
    door: Option<Door>,
    names: &mut Names<'_>,
) -> Result<(), DataError> {
    let mut name = names.one();
    let mut turn = Rotation::None;
    match door {
        Some(Door::Side(Direction::East)) => {}
        Some(Door::Side(Direction::North)) => turn = Rotation::Counterclockwise90,
        Some(Door::Side(Direction::West)) => turn = Rotation::Clockwise180,
        Some(Door::Side(Direction::South)) => turn = Rotation::Clockwise90,
        _ => name = names.one_secret(),
    }
    // `getZeroPositionWithTransform` of (1, 0, 0) in a 7 by 7 template.
    let zero: Pos = match turn {
        Rotation::None => [1, 0, 0],
        Rotation::Clockwise90 => [7, 0, 0],
        Rotation::Clockwise180 => [7, 0, 6],
        Rotation::Counterclockwise90 => [1, 0, 6],
    };
    let position = add(pos, rotation.apply(zero));
    pieces.add(&name, position, turn.then(rotation))
}

fn pair(
    pieces: &mut Pieces<'_>,
    (pos, rotation): (Pos, Rotation),
    (half, door): (Direction, Door),
    stairs: bool,
    names: &mut Names<'_>,
) -> Result<(), DataError> {
    match door {
        Door::Side(door) => {
            if let Some((turn, mirror, (east, south))) = side_layout(door, half) {
                let name = names.side_entrance(stairs);
                let position = at(pos, rotation, east, south);
                pieces.mirrored(&name, position, rotation.then(turn), mirror)?;
            } else if let Some((turn, (east, south))) = front_layout(door, half) {
                let name = names.front_entrance(stairs);
                pieces.add(&name, at(pos, rotation, east, south), rotation.then(turn))?;
            }
        }
        Door::Secret => {
            let (turn, east) = match half {
                Direction::East => (Rotation::Clockwise90, 15),
                Direction::South => (Rotation::None, 1),
                _ => return Ok(()),
            };
            let name = names.pair_secret();
            pieces.add(&name, at(pos, rotation, east, 0), rotation.then(turn))?;
        }
    }
    Ok(())
}

fn quad(
    pieces: &mut Pieces<'_>,
    (pos, rotation): (Pos, Rotation),
    (half, door): (Direction, Direction),
    names: &mut Names<'_>,
) -> Result<(), DataError> {
    use Direction::{East, North, South, West};
    use Rotation::{Clockwise90, Clockwise180, Counterclockwise90};
    let (none, flip_z, flip_x) = (Mirror::None, Mirror::LeftRight, Mirror::FrontBack);
    let (east, south, turn, mirror) = match (door, half) {
        (East, South) => (-7, 0, Rotation::None, none),
        (East, North) => (-7, 6, Rotation::None, flip_z),
        (North, East) => (1, 14, Counterclockwise90, none),
        (North, West) => (7, 14, Counterclockwise90, flip_z),
        (South, West) => (7, -8, Clockwise90, none),
        (South, East) => (1, -8, Clockwise90, flip_z),
        (West, North) => (15, 6, Clockwise180, none),
        (West, South) => (15, 0, Rotation::None, flip_x),
        _ => (0, 0, Rotation::None, none),
    };
    let name = names.quad();
    let position = at(pos, rotation, east, south);
    pieces.mirrored(&name, position, rotation.then(turn), mirror)
}

/// The walls around the room at the cell, with its door.
fn walls(
    pieces: &mut Pieces<'_>,
    plan: &Plan,
    floor: usize,
    (pos, rotation): (Pos, Rotation),
    (room, door, stairs_hall): ((i32, i32), Option<Door>, bool),
) -> Result<(), DataError> {
    let grid = if floor == 2 { &plan.third } else { &plan.base };
    let (x, y) = room;
    let id = plan.rooms[floor].get(x, y) & grid::ID_MASK;
    let (wall, door_piece) = if floor == 0 {
        ("indoors_wall_1", "indoors_door_1")
    } else {
        ("indoors_wall_2", "indoors_door_2")
    };
    let pick = |side: Direction| {
        if door == Some(Door::Side(side)) {
            door_piece
        } else {
            wall
        }
    };
    let other = |x: i32, y: i32| grid.is_house(x, y) && !plan.is_room((x, y), floor, id);
    if other(x - 1, y) {
        pieces.add(pick(Direction::West), pos, rotation)?;
    }
    if grid.get(x + 1, y) == CORRIDOR && !stairs_hall {
        pieces.add(pick(Direction::East), at(pos, rotation, 8, 0), rotation)?;
    }
    let turned = rotation.then(Rotation::Clockwise90);
    if other(x, y + 1) {
        let position = at(at(pos, rotation, 0, 7), rotation, 7, 0);
        pieces.add(pick(Direction::South), position, turned)?;
    }
    if grid.get(x, y - 1) == CORRIDOR && !stairs_hall {
        pieces.add(pick(Direction::North), at(pos, rotation, 7, -1), turned)?;
    }
    Ok(())
}

/// The rooms of one floor, cell by cell.
// complexity: 30, from before the limit (#1446)
pub(super) fn floor(
    pieces: &mut Pieces<'_>,
    plan: &Plan,
    floor: usize,
    (origin, rotation): (Pos, Rotation),
    random: &mut LegacyRandom,
) -> Result<(), DataError> {
    let grid = if floor == 2 { &plan.third } else { &plan.base };
    for y in 0..grid::SIZE {
        for x in 0..grid::SIZE {
            let start = floor == 2 && grid.get(x, y) == grid::START_ROOM;
            if grid.get(x, y) != grid::ROOM && !start {
                continue;
            }
            let data = plan.rooms[floor].get(x, y);
            let kind = data & grid::TYPE_MASK;
            let id = data & grid::ID_MASK;
            let stairs_hall = start && (data & grid::CORRIDOR_FLAG) != 0;
            let sides = if (data & grid::DOOR_FLAG) != 0 {
                corridor_sides(grid, (x, y))
            } else {
                Vec::new()
            };
            let door = if sides.is_empty() {
                (data & grid::ORIGIN_FLAG != 0).then_some(Door::Secret)
            } else {
                let drawn = java::index(random.next_int_bounded(java::count(sides.len())));
                Some(Door::Side(sides[drawn]))
            };
            let pos = go(cell(origin, rotation, (x, y)), rotation, Direction::West, 1);
            walls(
                pieces,
                plan,
                floor,
                (pos, rotation),
                ((x, y), door, stairs_hall),
            )?;
            let mut names = Names {
                first: floor == 0,
                random: &mut *random,
            };
            let spot = (pos, rotation);
            match (kind, door) {
                (grid::ROOM_1X1, _) => one(pieces, spot, door, &mut names)?,
                (grid::ROOM_1X2, Some(door)) => {
                    if let Some(half) = plan.half_of((x, y), floor, id) {
                        let stairs = data & grid::STAIRS_FLAG != 0;
                        pair(pieces, spot, (half, door), stairs, &mut names)?;
                    }
                }
                (grid::ROOM_2X2, Some(Door::Side(door))) => {
                    let mut half = door.clockwise();
                    if !plan.is_room(grid::step((x, y), half, 1), floor, id) {
                        half = half.opposite();
                    }
                    quad(pieces, spot, (half, door), &mut names)?;
                }
                (grid::ROOM_2X2, Some(Door::Secret)) => {
                    pieces.add("2x2_s1", at(pos, rotation, 1, 0), rotation)?;
                }
                _ => {}
            }
        }
    }
    Ok(())
}
