//! The byte forms of the queries and the answers.

use crate::world::db::records;
use alloc::vec::Vec;

use super::{FoundPath, MODES, PathAnswer, PathQuery};
use crate::world::db::Wire;

impl Wire for PathQuery {
    fn put(&self, out: &mut Vec<u8>) {
        self.id.put(out);
        let mode = MODES.iter().position(|&m| m == self.mode).unwrap_or(0);
        u8::try_from(mode).unwrap_or(0).put(out);
        self.feet.put(out);
        [self.width, self.height, self.step_height, self.follow_range].put(out);
        self.targets.put(out);
        self.reach.put(out);
        self.max_fall.put(out);
        let flags = [
            self.on_ground,
            self.in_water,
            self.can_float,
            self.can_pass_doors,
            self.can_open_doors,
            self.can_walk_over_fences,
            self.can_breach,
            self.can_walk_on_lava,
        ];
        let bits = flags.iter().rev().fold(0_u8, |b, &f| b << 1 | u8::from(f));
        bits.put(out);
        self.costs.put(out);
        self.seed.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let id = u32::take(input)?;
        let mode = *MODES.get(usize::from(u8::take(input)?))?;
        let feet = Wire::take(input)?;
        let [width, height, step_height, follow_range] = <[f32; 4]>::take(input)?;
        let targets = Wire::take(input)?;
        let (reach, max_fall) = (u32::take(input)?, u32::take(input)?);
        let bits = u8::take(input)?;
        let flag = |n: u8| bits & (1 << n) != 0;
        let costs = Wire::take(input)?;
        Some(Self {
            id,
            mode,
            feet,
            width,
            height,
            targets,
            reach,
            step_height,
            max_fall,
            follow_range,
            on_ground: flag(0),
            in_water: flag(1),
            can_float: flag(2),
            can_pass_doors: flag(3),
            can_open_doors: flag(4),
            can_walk_over_fences: flag(5),
            can_breach: flag(6),
            can_walk_on_lava: flag(7),
            costs,
            seed: u64::take(input)?,
        })
    }
}

records! {
    FoundPath { nodes, target, reached, distance, climb_to }
    PathAnswer { id, path }
}
