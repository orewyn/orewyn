//! The byte forms of the queries and the answers.

use alloc::string::String;
use alloc::vec::Vec;

use super::{SenseAnswer, SenseQuery, Sensed, Senses};
use crate::world::db::Wire;

fn put_uuid(v: u128, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_le_bytes());
}

struct Uuid(u128);

impl Wire for Uuid {
    fn put(&self, out: &mut Vec<u8>) {
        put_uuid(self.0, out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        let (head, rest) = input.split_first_chunk::<16>()?;
        *input = rest;
        Some(Self(u128::from_le_bytes(*head)))
    }
}

impl Wire for SenseQuery {
    fn put(&self, out: &mut Vec<u8>) {
        self.id.put(out);
        self.number.put(out);
        self.follow_range.to_bits().put(out);
        self.attack_target.map(Uuid).put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            id: u32::take(input)?,
            number: u32::take(input)?,
            follow_range: f32::from_bits(u32::take(input)?),
            attack_target: <Option<Uuid> as Wire>::take(input)?.map(|u| u.0),
        })
    }
}

impl Wire for Sensed {
    fn put(&self, out: &mut Vec<u8>) {
        put_uuid(self.uuid, out);
        self.kind.put(out);
        self.number.put(out);
        for v in self.position {
            v.put(out);
        }
        u8::from(self.visible).put(out);
        u8::from(self.attackable).put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            uuid: Uuid::take(input)?.0,
            kind: String::take(input)?,
            number: Wire::take(input)?,
            position: [f64::take(input)?, f64::take(input)?, f64::take(input)?],
            visible: u8::take(input)? != 0,
            attackable: u8::take(input)? != 0,
        })
    }
}

impl Wire for Senses {
    fn put(&self, out: &mut Vec<u8>) {
        self.entities.put(out);
        self.players.put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            entities: Wire::take(input)?,
            players: Wire::take(input)?,
        })
    }
}

impl Wire for SenseAnswer {
    fn put(&self, out: &mut Vec<u8>) {
        self.id.put(out);
        self.senses.put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            id: u32::take(input)?,
            senses: Wire::take(input)?,
        })
    }
}
