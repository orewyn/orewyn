//! The byte forms of the rays and the hits.

use alloc::string::String;
use alloc::vec::Vec;

use super::{BlockHit, Blocks, Entities, EntityHit, Fluids, Ray, RayHit, Shape};
use crate::world::behaviour::Side;
use crate::world::db::Wire;

struct Uuid(u128);

impl Wire for Uuid {
    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.0.to_le_bytes());
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        let (head, rest) = input.split_first_chunk::<16>()?;
        *input = rest;
        Some(Self(u128::from_le_bytes(*head)))
    }
}

fn put_point(point: [f64; 3], out: &mut Vec<u8>) {
    for v in point {
        v.put(out);
    }
}

fn take_point(input: &mut &[u8]) -> Option<[f64; 3]> {
    Some([f64::take(input)?, f64::take(input)?, f64::take(input)?])
}

const SIDES: [Side; 6] = [
    Side::Down,
    Side::Up,
    Side::North,
    Side::South,
    Side::West,
    Side::East,
];

fn take_side(input: &mut &[u8]) -> Option<Side> {
    SIDES.get(usize::from(u8::take(input)?)).copied()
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

impl Wire for Entities {
    fn put(&self, out: &mut Vec<u8>) {
        self.margin.to_bits().put(out);
        self.kinds.put(out);
        let skip: Vec<Uuid> = self.skip.iter().copied().map(Uuid).collect();
        skip.put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            margin: f32::from_bits(u32::take(input)?),
            kinds: Wire::take(input)?,
            skip: <Vec<Uuid> as Wire>::take(input)?
                .into_iter()
                .map(|u| u.0)
                .collect(),
        })
    }
}

impl Wire for Ray {
    fn put(&self, out: &mut Vec<u8>) {
        put_point(self.from, out);
        put_point(self.to, out);
        self.blocks.put(out);
        self.entities.put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            from: take_point(input)?,
            to: take_point(input)?,
            blocks: Wire::take(input)?,
            entities: Wire::take(input)?,
        })
    }
}

impl Wire for BlockHit {
    fn put(&self, out: &mut Vec<u8>) {
        for v in self.pos {
            v.cast_unsigned().put(out);
        }
        (self.face as u8).put(out);
        put_point(self.point, out);
        self.state.put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        let mut at = || u32::take(input).map(u32::cast_signed);
        Some(Self {
            pos: [at()?, at()?, at()?],
            face: take_side(input)?,
            point: take_point(input)?,
            state: u32::take(input)?,
        })
    }
}

impl Wire for EntityHit {
    fn put(&self, out: &mut Vec<u8>) {
        Uuid(self.uuid).put(out);
        self.kind.put(out);
        self.number.put(out);
        u8::from(self.player.is_some()).put(out);
        if let Some((slot, generation)) = self.player {
            slot.put(out);
            generation.put(out);
        }
        (self.face as u8).put(out);
        put_point(self.point, out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            uuid: Uuid::take(input)?.0,
            kind: String::take(input)?,
            number: Wire::take(input)?,
            player: match u8::take(input)? {
                0 => None,
                _ => Some((u32::take(input)?, u32::take(input)?)),
            },
            face: take_side(input)?,
            point: take_point(input)?,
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
