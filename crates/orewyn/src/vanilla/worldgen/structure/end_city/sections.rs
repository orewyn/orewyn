//! The sections of a city, each a few pieces that may grow further ones.

use super::super::geom::{BBox, Pos, Rotation, add};
use super::super::library::Library;
use super::super::turn::Mirror;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::template_piece::template_box;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// How deep the sections of a city nest.
const MAX_DEPTH: i32 = 8;
const TOWER_BRIDGES: [(Rotation, Pos); 4] = [
    (Rotation::None, [1, -1, 0]),
    (Rotation::Clockwise90, [6, -1, 1]),
    (Rotation::Counterclockwise90, [0, -1, 5]),
    (Rotation::Clockwise180, [5, -1, 6]),
];
const FAT_TOWER_BRIDGES: [(Rotation, Pos); 4] = [
    (Rotation::None, [4, -1, 0]),
    (Rotation::Clockwise90, [12, -1, 4]),
    (Rotation::Counterclockwise90, [0, -1, 8]),
    (Rotation::Clockwise180, [8, -1, 12]),
];

#[derive(Clone, Copy, Debug)]
pub(super) struct Part {
    pub(super) name: &'static str,
    pub(super) position: Pos,
    pub(super) rotation: Rotation,
    /// Whether its air replaces what is there.
    pub(super) overwrite: bool,
    pub(super) bbox: BBox,
    pub(super) depth: i32,
}

#[derive(Clone, Copy)]
pub(super) enum Section {
    /// A house, which may carry a tower.
    House,
    Tower,
    Bridge,
    FatTower,
}

pub(super) struct Builder<'a> {
    pub(super) library: &'a Library,
    pub(super) random: LegacyRandom,
    /// A city has at most one ship, even if the bridge that drew it is dropped.
    pub(super) ship: bool,
}

/// The pieces of one section as it is being made.
pub(super) type Parts = Vec<Part>;

impl Builder<'_> {
    pub(super) fn part(
        &self,
        name: &'static str,
        position: Pos,
        rotation: Rotation,
        overwrite: bool,
    ) -> Result<Part, DataError> {
        let size = self
            .library
            .template(&format!("minecraft:end_city/{name}"))?
            .size;
        let bbox = template_box(position, size, Mirror::None, rotation);
        Ok(Part {
            name,
            position,
            rotation,
            overwrite,
            bbox,
            depth: 0,
        })
    }

    /// Adds a piece at `offset` from `parent`, in the parent's turn, and returns it.
    pub(super) fn add(
        &self,
        out: &mut Parts,
        parent: &Part,
        offset: Pos,
        (name, rotation, overwrite): (&'static str, Rotation, bool),
    ) -> Result<Part, DataError> {
        let position = add(parent.position, parent.rotation.apply(offset));
        let part = self.part(name, position, rotation, overwrite)?;
        out.push(part);
        Ok(part)
    }

    /// `recursiveChildren`: adds a section to `out` unless it runs into another one.
    pub(super) fn section(
        &mut self,
        kind: Section,
        depth: i32,
        (parent, offset): (&Part, Pos),
        out: &mut Parts,
    ) -> Result<bool, DataError> {
        if depth > MAX_DEPTH {
            return Ok(false);
        }
        let mut children = Parts::new();
        let made = match kind {
            Section::House => self.house(depth, (parent, offset), &mut children)?,
            Section::Tower => self.tower(depth, parent, &mut children)?,
            Section::Bridge => self.bridge(depth, parent, &mut children)?,
            Section::FatTower => self.fat_tower(depth, parent, &mut children)?,
        };
        if !made {
            return Ok(false);
        }
        let tag = self.random.next_int();
        for child in &mut children {
            child.depth = tag;
            let hit = out.iter().find(|p| p.bbox.intersects(&child.bbox));
            if hit.is_some_and(|p| p.depth != parent.depth) {
                return Ok(false);
            }
        }
        out.append(&mut children);
        Ok(true)
    }

    fn house(
        &mut self,
        depth: i32,
        (parent, offset): (&Part, Pos),
        out: &mut Parts,
    ) -> Result<bool, DataError> {
        let rot = parent.rotation;
        let base = self.add(out, parent, offset, ("base_floor", rot, true))?;
        let floors = self.random.next_int_bounded(3);
        if floors == 0 {
            self.add(out, &base, [-1, 4, -1], ("base_roof", rot, true))?;
            return Ok(true);
        }
        let mut last = self.add(out, &base, [-1, 0, -1], ("second_floor_2", rot, false))?;
        last = if floors == 1 {
            self.add(out, &last, [-1, 8, -1], ("second_roof", rot, false))?
        } else {
            let third = self.add(out, &last, [-1, 4, -1], ("third_floor_2", rot, false))?;
            self.add(out, &third, [-1, 8, -1], ("third_roof", rot, true))?
        };
        self.section(Section::Tower, depth + 1, (&last, [0; 3]), out)?;
        Ok(true)
    }

    fn tower(&mut self, depth: i32, parent: &Part, out: &mut Parts) -> Result<bool, DataError> {
        let rot = parent.rotation;
        let x = 3 + self.random.next_int_bounded(2);
        let z = 3 + self.random.next_int_bounded(2);
        let base = self.add(out, parent, [x, -3, z], ("tower_base", rot, true))?;
        let mut last = self.add(out, &base, [0, 7, 0], ("tower_piece", rot, true))?;
        let mut bridged = (self.random.next_int_bounded(3) == 0).then_some(last);
        let height = 1 + self.random.next_int_bounded(3);
        for i in 0..height {
            last = self.add(out, &last, [0, 4, 0], ("tower_piece", rot, true))?;
            if i < height - 1 && self.random.next_boolean() {
                bridged = Some(last);
            }
        }
        if let Some(from) = bridged {
            self.bridges(depth, &from, &TOWER_BRIDGES, out)?;
        } else if depth != 7 {
            return self.section(Section::FatTower, depth + 1, (&last, [0; 3]), out);
        }
        self.add(out, &last, [-1, 4, -1], ("tower_top", rot, true))?;
        Ok(true)
    }

    fn bridges(
        &mut self,
        depth: i32,
        from: &Part,
        ways: &[(Rotation, Pos)],
        out: &mut Parts,
    ) -> Result<(), DataError> {
        for &(turn, offset) in ways {
            if self.random.next_boolean() {
                let end = ("bridge_end", from.rotation.then(turn), true);
                let start = self.add(out, from, offset, end)?;
                self.section(Section::Bridge, depth + 1, (&start, [0; 3]), out)?;
            }
        }
        Ok(())
    }

    fn bridge(&mut self, depth: i32, parent: &Part, out: &mut Parts) -> Result<bool, DataError> {
        let rot = parent.rotation;
        let length = self.random.next_int_bounded(4) + 1;
        let mut last = self.add(out, parent, [0, 0, -4], ("bridge_piece", rot, true))?;
        if let Some(first) = out.last_mut() {
            first.depth = -1;
        }
        last.depth = -1;
        let mut next_y = 0;
        for _ in 0..length {
            // Plain bridge or stairs, then which stairs.
            let (name, z, rise) = if self.random.next_boolean() {
                ("bridge_piece", -4, 0)
            } else {
                self.stairs()
            };
            last = self.add(out, &last, [0, next_y, z], (name, rot, true))?;
            next_y = rise;
        }
        if !self.ship && self.random.next_int_bounded(10 - depth) == 0 {
            let x = -8 + self.random.next_int_bounded(8);
            let z = -70 + self.random.next_int_bounded(10);
            self.add(out, &last, [x, next_y, z], ("ship", rot, true))?;
            self.ship = true;
        } else {
            let door = [-3, next_y + 1, -11];
            if !self.section(Section::House, depth + 1, (&last, door), out)? {
                return Ok(false);
            }
        }
        let back = rot.then(Rotation::Clockwise180);
        self.add(out, &last, [4, next_y, 0], ("bridge_end", back, true))?;
        if let Some(end) = out.last_mut() {
            end.depth = -1;
        }
        Ok(true)
    }

    fn stairs(&mut self) -> (&'static str, i32, i32) {
        if self.random.next_boolean() {
            ("bridge_steep_stairs", -4, 4)
        } else {
            ("bridge_gentle_stairs", -8, 4)
        }
    }

    fn fat_tower(&mut self, depth: i32, parent: &Part, out: &mut Parts) -> Result<bool, DataError> {
        let rot = parent.rotation;
        let base = self.add(out, parent, [-3, 4, -3], ("fat_tower_base", rot, true))?;
        let mut last = self.add(out, &base, [0, 4, 0], ("fat_tower_middle", rot, true))?;
        for _ in 0..2 {
            if self.random.next_int_bounded(3) == 0 {
                break;
            }
            last = self.add(out, &last, [0, 8, 0], ("fat_tower_middle", rot, true))?;
            self.bridges(depth, &last, &FAT_TOWER_BRIDGES, out)?;
        }
        self.add(out, &last, [-2, 8, -2], ("fat_tower_top", rot, true))?;
        Ok(true)
    }
}
