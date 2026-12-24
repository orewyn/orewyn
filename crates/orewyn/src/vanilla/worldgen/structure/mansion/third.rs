//! `setupThirdFloor`: stairs in one room of the second floor, and corridors from it.

use super::super::geom::Direction;
use super::grid::{
    BLOCKED, CORRIDOR_FLAG, DOOR_FLAG, HORIZONTAL, ID_MASK, Plan, ROOM_1X2, SIZE, STAIRS_FLAG,
    START_ROOM, TYPE_MASK, clean_edges, recursive_corridor, step,
};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

impl Plan {
    fn block_third(&mut self) {
        self.third.fill((0, 0), (SIZE, SIZE), BLOCKED);
    }

    /// `setupThirdFloor`: stairs in one room of the second floor, and corridors from it.
    pub(super) fn third_floor(&mut self, random: &mut LegacyRandom) {
        let with_door: Vec<(i32, i32)> = (0..SIZE)
            .flat_map(|y| (0..SIZE).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let data = self.rooms[1].get(x, y);
                (data & TYPE_MASK) == ROOM_1X2 && (data & DOOR_FLAG) != 0
            })
            .collect();
        if with_door.is_empty() {
            return self.block_third();
        }
        let room = with_door[java::index(random.next_int_bounded(java::count(with_door.len())))];
        let data = self.rooms[1].get(room.0, room.1);
        self.rooms[1].set(room.0, room.1, data | STAIRS_FLAG);
        let Some(dir) = self.half_of(room, 1, data & ID_MASK) else {
            return self.block_third();
        };
        let end = step(room, dir, 1);
        for y in 0..SIZE {
            for x in 0..SIZE {
                if !self.base.is_house(x, y) {
                    self.third.set(x, y, BLOCKED);
                } else if (x, y) == room {
                    self.third.set(x, y, START_ROOM);
                } else if (x, y) == end {
                    self.third.set(x, y, START_ROOM);
                    self.rooms[2].set(x, y, CORRIDOR_FLAG);
                }
            }
        }
        let ways: Vec<Direction> = HORIZONTAL
            .into_iter()
            .filter(|&d| {
                let (x, y) = step(end, d, 1);
                self.third.get(x, y) == 0
            })
            .collect();
        if ways.is_empty() {
            self.block_third();
            self.rooms[1].set(room.0, room.1, data);
            return;
        }
        let way = ways[java::index(random.next_int_bounded(java::count(ways.len())))];
        recursive_corridor(&mut self.third, random, step(end, way, 1), way, 4);
        while clean_edges(&mut self.third) {}
    }
}
