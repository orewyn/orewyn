//! The byte forms of what a batch is made of.

#![allow(
    clippy::option_option,
    reason = "the outer one is for bytes that are not valid, the inner one for a value that is absent"
)]

use crate::world::db::records;
use alloc::vec::Vec;

use super::{MobBatch, MobForage, MobPeer, MobPlayer, MobSense};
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

pub(super) fn put_maybe<T: Wire + Copy>(value: Option<impl Into<[T; 3]>>, out: &mut Vec<u8>) {
    u8::from(value.is_some()).put(out);
    if let Some(v) = value {
        put_point(v.into(), out);
    }
}

pub(super) fn maybe<T: Wire, P: From<[T; 3]>>(input: &mut &[u8]) -> Option<Option<P>> {
    match u8::take(input)? {
        0 => Some(None),
        _ => point(input).map(|p| Some(p.into())),
    }
}

pub(super) fn put_id(id: u128, out: &mut Vec<u8>) {
    id.put(out);
}

pub(super) fn take_id(input: &mut &[u8]) -> Option<u128> {
    u128::take(input)
}

records! {
    MobPlayer { id, feet, eye_y, held, frightening, harmless }
    MobPeer { id, feet, baby, in_love }
    MobHive { hive, door }
    MobBatch { players, peers, undead, feared, mobs }
}

impl MobBatch {
    /// The bytes of this batch with `mobs` in place of its own, so that asking about some of
    /// the mobs copies none of them.
    #[must_use]
    pub fn encode_with(&self, mobs: &[&MobSense]) -> Vec<u8> {
        let mut out = Vec::new();
        self.players.put(&mut out);
        self.peers.put(&mut out);
        self.undead.put(&mut out);
        self.feared.put(&mut out);
        // As the `Vec` of the record above.
        u32::try_from(mobs.len()).unwrap_or(u32::MAX).put(&mut out);
        for mob in mobs {
            mob.put(&mut out);
        }
        out
    }
}

impl Wire for MobForage {
    fn put(&self, out: &mut Vec<u8>) {
        [self.nectar, self.homeward, self.found.is_some()].put(out);
        if let Some(found) = self.found {
            put_maybe(found.flower, out);
            found.hive.put(out);
        }
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let [nectar, homeward, has_found] = <[bool; 3]>::take(input)?;
        let mut found = None;
        if has_found {
            let flower = maybe(input)?;
            let hive = match u8::take(input)? {
                0 => None,
                _ => Some(MobHive::take(input)?),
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
