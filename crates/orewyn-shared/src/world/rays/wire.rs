//! The byte forms of the rays and the hits.

use crate::world::db::records;
use alloc::string::String;
use alloc::vec::Vec;

use super::{BlockHit, Blocks, Entities, EntityHit, Fluids, Ray, RayHit, Shape};
use crate::world::behaviour::Side;
use crate::world::db::Wire;

const SIDES: [Side; 6] = [
    Side::Down,
    Side::Up,
    Side::North,
    Side::South,
    Side::West,
    Side::East,
];

impl Wire for Side {
    fn put(&self, out: &mut Vec<u8>) {
        (*self as u8).put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        SIDES.get(usize::from(u8::take(input)?)).copied()
    }
}

impl Wire for Blocks {
    fn put(&self, out: &mut Vec<u8>) {
        u8::from(self.shape == Shape::Collision).put(out);
        match self.fluids {
            Fluids::None => 0u8,
            Fluids::Sources => 1,
            Fluids::Any => 2,
        }
        .put(out);
        self.through.put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        let shape = match u8::take(input)? {
            0 => Shape::Outline,
            1 => Shape::Collision,
            _ => return None,
        };
        let fluids = match u8::take(input)? {
            0 => Fluids::None,
            1 => Fluids::Sources,
            2 => Fluids::Any,
            _ => return None,
        };
        Some(Self {
            shape,
            fluids,
            through: Wire::take(input)?,
        })
    }
}

records! {
    Entities { margin, kinds, skip }
    Ray { from, to, blocks, entities }
    BlockHit { pos, face, point, state }
}

impl Wire for EntityHit {
    fn put(&self, out: &mut Vec<u8>) {
        self.uuid.put(out);
        self.kind.put(out);
        self.number.put(out);
        u8::from(self.player.is_some()).put(out);
        if let Some((slot, generation)) = self.player {
            slot.put(out);
            generation.put(out);
        }
        self.face.put(out);
        self.point.put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            uuid: u128::take(input)?,
            kind: String::take(input)?,
            number: Wire::take(input)?,
            player: match u8::take(input)? {
                0 => None,
                _ => Some((u32::take(input)?, u32::take(input)?)),
            },
            face: Side::take(input)?,
            point: Wire::take(input)?,
        })
    }
}

impl Wire for RayHit {
    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Self::Block(hit) => {
                out.push(0);
                hit.put(out);
            }
            Self::Entity(hit) => {
                out.push(1);
                hit.put(out);
            }
        }
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        match u8::take(input)? {
            0 => Wire::take(input).map(Self::Block),
            1 => Wire::take(input).map(Self::Entity),
            _ => None,
        }
    }
}
