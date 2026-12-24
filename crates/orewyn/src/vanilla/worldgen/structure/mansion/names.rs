//! `FloorRoomCollection`: the templates of each floor, and where a 1 by 2 room goes.

use super::super::geom::{Direction, Mirror, Rotation};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// The template names of the rooms of a floor (`FloorRoomCollection`).
pub(super) struct Names<'a> {
    pub(super) first: bool,
    pub(super) random: &'a mut LegacyRandom,
}

impl Names<'_> {
    fn draw(&mut self, stem: &str, count: i32) -> String {
        format!("{stem}{}", self.random.next_int_bounded(count) + 1)
    }

    pub(super) fn one(&mut self) -> String {
        let stem = if self.first { "1x1_a" } else { "1x1_b" };
        self.draw(stem, 5)
    }

    pub(super) fn one_secret(&mut self) -> String {
        self.draw("1x1_as", 4)
    }

    pub(super) fn side_entrance(&mut self, stairs: bool) -> String {
        match (self.first, stairs) {
            (true, _) => self.draw("1x2_a", 9),
            (false, true) => "1x2_c_stairs".to_owned(),
            (false, false) => self.draw("1x2_c", 4),
        }
    }

    pub(super) fn front_entrance(&mut self, stairs: bool) -> String {
        match (self.first, stairs) {
            (true, _) => self.draw("1x2_b", 5),
            (false, true) => "1x2_d_stairs".to_owned(),
            (false, false) => self.draw("1x2_d", 5),
        }
    }

    pub(super) fn pair_secret(&mut self) -> String {
        if self.first {
            self.draw("1x2_s", 2)
        } else {
            self.draw("1x2_se", 1)
        }
    }

    pub(super) fn quad(&mut self) -> String {
        if self.first {
            self.draw("2x2_a", 4)
        } else {
            self.draw("2x2_b", 5)
        }
    }
}

/// The turn, mirror and offset of a 1 by 2 room whose door leads out of its side.
pub(super) fn side_layout(
    door: Direction,
    half: Direction,
) -> Option<(Rotation, Mirror, (i32, i32))> {
    use Direction::{East, North, South, West};
    use Rotation::{Clockwise90, Clockwise180, Counterclockwise90};
    let (none, flip_z, flip_x) = (Mirror::None, Mirror::LeftRight, Mirror::FrontBack);
    Some(match (door, half) {
        (East, South) => (Rotation::None, none, (1, 0)),
        (East, North) => (Rotation::None, flip_z, (1, 6)),
        (West, North) => (Clockwise180, none, (7, 6)),
        (West, South) => (Rotation::None, flip_x, (7, 0)),
        (South, East) => (Clockwise90, flip_z, (1, 0)),
        (South, West) => (Clockwise90, none, (7, 0)),
        (North, West) => (Clockwise90, flip_x, (7, 6)),
        (North, East) => (Counterclockwise90, none, (1, 6)),
        _ => return None,
    })
}

/// The turn and offset of a 1 by 2 room entered through its end.
pub(super) fn front_layout(door: Direction, half: Direction) -> Option<(Rotation, (i32, i32))> {
    use Direction::{East, North, South, West};
    Some(match (door, half) {
        (South, North) => (Rotation::None, (1, -8)),
        (North, South) => (Rotation::Clockwise180, (7, 14)),
        (West, East) => (Rotation::Clockwise90, (15, 0)),
        (East, West) => (Rotation::Counterclockwise90, (-7, 6)),
        _ => return None,
    })
}
