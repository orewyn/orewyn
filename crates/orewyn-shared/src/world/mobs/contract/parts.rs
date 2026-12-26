//! The byte forms of what a batch is made of.

#![allow(
    clippy::option_option,
    reason = "the outer one is for bytes that are not valid, the inner one for a value that is absent"
)]

use alloc::vec::Vec;

use super::{MobForage, MobPeer, MobPlayer};
use crate::world::db::Wire;
use crate::world::mobs::{MobHive, MobSurroundings};

pub(super) fn put_point<T: Wire + Copy>(point: [T; 3], out: &mut Vec<u8>) {
    for v in point {
        v.put(out);
    }
}

pub(super) fn point<T: Wire>(input: &mut &[u8]) -> Option<[T; 3]> {
    Some([T::take(input)?, T::take(input)?, T::take(input)?])
}

pub(super) fn put_maybe<T: Wire + Copy>(value: Option<[T; 3]>, out: &mut Vec<u8>) {
    u8::from(value.is_some()).put(out);
    if let Some(v) = value {
        put_point(v, out);
    }
}

pub(super) fn maybe<T: Wire>(input: &mut &[u8]) -> Option<Option<[T; 3]>> {
    match u8::take(input)? {
        0 => Some(None),
        _ => point(input).map(Some),
    }
}

pub(super) fn put_id(id: u128, out: &mut Vec<u8>) {
    out.extend_from_slice(&id.to_le_bytes());
}

pub(super) fn take_id(input: &mut &[u8]) -> Option<u128> {
    let (head, rest) = input.split_at_checked(16)?;
    *input = rest;
    head.try_into().ok().map(u128::from_le_bytes)
}

impl Wire for MobPlayer {
    fn put(&self, out: &mut Vec<u8>) {
        put_id(self.id, out);
        put_point(self.feet, out);
        self.eye_y.put(out);
        for item in &self.held {
            item.put(out);
        }
        u8::from(self.frightening).put(out);
        u8::from(self.harmless).put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            id: take_id(input)?,
            feet: point(input)?,
            eye_y: f64::take(input)?,
            held: [Wire::take(input)?, Wire::take(input)?],
            frightening: u8::take(input)? != 0,
            harmless: u8::take(input)? != 0,
        })
    }
}

impl Wire for MobPeer {
    fn put(&self, out: &mut Vec<u8>) {
        put_id(self.id, out);
        put_point(self.feet, out);
        u8::from(self.baby).put(out);
        u8::from(self.in_love).put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            id: take_id(input)?,
            feet: point(input)?,
            baby: u8::take(input)? != 0,
            in_love: u8::take(input)? != 0,
        })
    }
}

impl Wire for MobForage {
    fn put(&self, out: &mut Vec<u8>) {
        u8::from(self.nectar).put(out);
        u8::from(self.homeward).put(out);
        u8::from(self.found.is_some()).put(out);
        if let Some(found) = self.found {
            put_maybe(found.flower, out);
            u8::from(found.hive.is_some()).put(out);
            if let Some(hive) = found.hive {
                put_point(hive.hive, out);
                put_point(hive.door, out);
            }
        }
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let nectar = u8::take(input)? != 0;
        let homeward = u8::take(input)? != 0;
        let mut found = None;
        if u8::take(input)? != 0 {
            let flower = maybe(input)?;
            let hive = match u8::take(input)? {
                0 => None,
                _ => Some(MobHive {
                    hive: point_i32(input)?,
                    door: point_i32(input)?,
                }),
            };
            found = Some(MobSurroundings { flower, hive });
        }
        Some(Self {
            nectar,
            homeward,
            found,
        })
    }
}

fn point_i32(input: &mut &[u8]) -> Option<[i32; 3]> {
    point(input)
}
