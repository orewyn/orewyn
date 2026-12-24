//! The byte forms of the queries and the answers.

use alloc::string::String;
use alloc::vec::Vec;

use super::{FoundPath, MODES, PathAnswer, PathQuery};
use crate::world::db::Wire;

fn put_float(v: f32, out: &mut Vec<u8>) {
    v.to_bits().put(out);
}

fn take_float(input: &mut &[u8]) -> Option<f32> {
    u32::take(input).map(f32::from_bits)
}

/// A block position on the wire.
struct At([i32; 3]);

impl Wire for At {
    fn put(&self, out: &mut Vec<u8>) {
        for v in self.0 {
            v.cast_unsigned().put(out);
        }
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        let mut at = [0; 3];
        for v in &mut at {
            *v = u32::take(input)?.cast_signed();
        }
        Some(Self(at))
    }
}

fn put_positions(all: &[[i32; 3]], out: &mut Vec<u8>) {
    all.iter().map(|&p| At(p)).collect::<Vec<_>>().put(out);
}

fn take_positions(input: &mut &[u8]) -> Option<Vec<[i32; 3]>> {
    Some(Vec::<At>::take(input)?.into_iter().map(|a| a.0).collect())
}

/// A path type's cost on the wire.
struct Cost(String, f32);

impl Wire for Cost {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
        put_float(self.1, out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self(String::take(input)?, take_float(input)?))
    }
}

impl Wire for PathQuery {
    fn put(&self, out: &mut Vec<u8>) {
        self.id.put(out);
        let mode = MODES.iter().position(|&m| m == self.mode).unwrap_or(0);
        u8::try_from(mode).unwrap_or(0).put(out);
        for v in self.feet {
            v.put(out);
        }
        for v in [self.width, self.height, self.step_height, self.follow_range] {
            put_float(v, out);
        }
        put_positions(&self.targets, out);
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
        ];
        let bits = flags.iter().rev().fold(0_u8, |b, &f| b << 1 | u8::from(f));
        bits.put(out);
        let costs = self.costs.iter().map(|(n, c)| Cost(n.clone(), *c));
        costs.collect::<Vec<_>>().put(out);
        self.seed.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let id = u32::take(input)?;
        let mode = *MODES.get(usize::from(u8::take(input)?))?;
        let feet = [f64::take(input)?, f64::take(input)?, f64::take(input)?];
        let [width, height, step_height, follow_range] = [
            take_float(input)?,
            take_float(input)?,
            take_float(input)?,
            take_float(input)?,
        ];
        let targets = take_positions(input)?;
        let (reach, max_fall) = (u32::take(input)?, u32::take(input)?);
        let bits = u8::take(input)?;
        let flag = |n: u8| bits & (1 << n) != 0;
        let costs = Vec::<Cost>::take(input)?;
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
            costs: costs.into_iter().map(|c| (c.0, c.1)).collect(),
            seed: u64::take(input)?,
        })
    }
}

impl Wire for FoundPath {
    fn put(&self, out: &mut Vec<u8>) {
        put_positions(&self.nodes, out);
        At(self.target).put(out);
        u8::from(self.reached).put(out);
        put_float(self.distance, out);
        self.climb_to.map(At).put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            nodes: take_positions(input)?,
            target: At::take(input)?.0,
            reached: u8::take(input)? != 0,
            distance: take_float(input)?,
            climb_to: <Option<At> as Wire>::take(input)?.map(|a| a.0),
        })
    }
}

impl Wire for PathAnswer {
    fn put(&self, out: &mut Vec<u8>) {
        self.id.put(out);
        self.path.put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            id: u32::take(input)?,
            path: Wire::take(input)?,
        })
    }
}
