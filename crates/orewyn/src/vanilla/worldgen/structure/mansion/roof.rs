//! `createRoof`: the roof over a floor, and the low walls where the floor above steps back.

use super::super::geom::{Direction, Pos, Rotation, add};
use super::grid::{self, Grid};
use super::place::cell;
use super::{Pieces, go};
use crate::vanilla::worldgen::data::DataError;

/// One cell of the floor under the roof.
struct Spot<'a> {
    grid: &'a Grid,
    at: (i32, i32),
    pos: Pos,
    rotation: Rotation,
}

impl Spot<'_> {
    fn house(&self, dx: i32, dy: i32) -> bool {
        self.grid.is_house(self.at.0 + dx, self.at.1 + dy)
    }

    /// Places a piece moved east and south from the cell, turned `turn` further.
    fn add(
        &self,
        pieces: &mut Pieces<'_>,
        name: &str,
        (east, south): (i32, i32),
        turn: Rotation,
    ) -> Result<(), DataError> {
        let at = go(self.pos, self.rotation, Direction::East, east);
        let at = go(at, self.rotation, Direction::South, south);
        pieces.add(name, at, self.rotation.then(turn))
    }

    /// The roof tile and the eaves along the open sides.
    fn tile(&self, pieces: &mut Pieces<'_>) -> Result<(), DataError> {
        use Rotation::{Clockwise90, Clockwise180, Counterclockwise90};
        pieces.add("roof", add(self.pos, [0, 3, 0]), self.rotation)?;
        if !self.house(1, 0) {
            self.add(pieces, "roof_front", (6, 0), Rotation::None)?;
        }
        if !self.house(-1, 0) {
            self.add(pieces, "roof_front", (0, 7), Clockwise180)?;
        }
        if !self.house(0, -1) {
            self.add(pieces, "roof_front", (-1, 0), Counterclockwise90)?;
        }
        if !self.house(0, 1) {
            self.add(pieces, "roof_front", (6, 6), Clockwise90)?;
        }
        Ok(())
    }

    /// The walls of a cell that another floor covers.
    fn small_walls(&self, pieces: &mut Pieces<'_>) -> Result<(), DataError> {
        use Rotation::{Clockwise90, Clockwise180, Counterclockwise90};
        let (east, west) = (!self.house(1, 0), !self.house(-1, 0));
        let (north, south) = (!self.house(0, -1), !self.house(0, 1));
        let walls = [
            (east, (7, 0), Rotation::None),
            (west, (-1, 6), Clockwise180),
            (north, (0, -1), Counterclockwise90),
            (south, (6, 7), Clockwise90),
        ];
        for (open, offset, turn) in walls {
            if open {
                self.add(pieces, "small_wall", offset, turn)?;
            }
        }
        let corners = [
            (east && north, (7, -2), Rotation::None),
            (east && south, (8, 7), Clockwise90),
            (west && north, (-2, -1), Counterclockwise90),
            (west && south, (-1, 8), Clockwise180),
        ];
        for (open, offset, turn) in corners {
            if open {
                self.add(pieces, "small_wall_corner", offset, turn)?;
            }
        }
        Ok(())
    }

    /// The corners of the roof on the east side.
    fn east_corners(&self, pieces: &mut Pieces<'_>) -> Result<(), DataError> {
        use Rotation::{Clockwise90, Counterclockwise90};
        if !self.house(0, 1) {
            self.add(pieces, "roof_corner", (6, 6), Rotation::None)?;
        } else if self.house(1, 1) {
            self.add(pieces, "roof_inner_corner", (6, 5), Rotation::None)?;
        }
        if !self.house(0, -1) {
            self.add(pieces, "roof_corner", (6, 0), Counterclockwise90)?;
        } else if self.house(1, -1) {
            self.add(pieces, "roof_inner_corner", (9, -2), Clockwise90)?;
        }
        Ok(())
    }

    /// The corners of the roof on the west side.
    fn west_corners(&self, pieces: &mut Pieces<'_>) -> Result<(), DataError> {
        use Rotation::{Clockwise90, Clockwise180, Counterclockwise90};
        if !self.house(0, 1) {
            self.add(pieces, "roof_corner", (0, 6), Clockwise90)?;
        } else if self.house(-1, 1) {
            self.add(pieces, "roof_inner_corner", (-3, 8), Counterclockwise90)?;
        }
        if !self.house(0, -1) {
            self.add(pieces, "roof_corner", (0, 0), Clockwise180)?;
        } else if self.house(-1, -1) {
            self.add(pieces, "roof_inner_corner", (0, 1), Clockwise180)?;
        }
        Ok(())
    }
}

pub(super) fn roof(
    pieces: &mut Pieces<'_>,
    origin: Pos,
    rotation: Rotation,
    grid: &Grid,
    above: Option<&Grid>,
) -> Result<(), DataError> {
    let spots = || {
        (0..grid::SIZE)
            .flat_map(|y| (0..grid::SIZE).map(move |x| (x, y)))
            .filter(|&(x, y)| grid.is_house(x, y))
            .map(|at| Spot {
                grid,
                at,
                pos: cell(origin, rotation, at),
                rotation,
            })
    };
    let covered = |s: &Spot| above.is_some_and(|a| a.is_house(s.at.0, s.at.1));
    for spot in spots().filter(|s| !covered(s)) {
        spot.tile(pieces)?;
    }
    for spot in spots().filter(covered) {
        spot.small_walls(pieces)?;
    }
    for spot in spots().filter(|s| !covered(s)) {
        if !spot.house(1, 0) {
            spot.east_corners(pieces)?;
        }
        if !spot.house(-1, 0) {
            spot.west_corners(pieces)?;
        }
    }
    Ok(())
}
