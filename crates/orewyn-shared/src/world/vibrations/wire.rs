//! The byte forms of the listeners and of what they hear.

use alloc::string::String;
use alloc::vec::Vec;

use super::{Cause, Ear, Heard, Listener, Vibration};
use crate::world::BlockPos;
use crate::world::db::Wire;

impl Wire for Listener {
    fn put(&self, out: &mut Vec<u8>) {
        self.id.put(out);
        self.range.put(out);
        match self.ear {
            Ear::Block(position) => {
                0u8.put(out);
                for v in <[i32; 3]>::from(position) {
                    v.cast_unsigned().put(out);
                }
            }
            Ear::Mob(number) => {
                1u8.put(out);
                number.put(out);
            }
        }
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        let id = u32::take(input)?;
        let range = u8::take(input)?;
        let ear = match u8::take(input)? {
            0 => {
                let mut at = || u32::take(input).map(u32::cast_signed);
                Ear::Block(BlockPos::new(at()?, at()?, at()?))
            }
            1 => Ear::Mob(u32::take(input)?),
            _ => return None,
        };
        Some(Self { id, ear, range })
    }
}

impl Wire for Cause {
    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.uuid.to_le_bytes());
        self.kind.put(out);
        self.number.put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        let (head, rest) = input.split_first_chunk::<16>()?;
        *input = rest;
        Some(Self {
            uuid: u128::from_le_bytes(*head),
            kind: String::take(input)?,
            number: Wire::take(input)?,
        })
    }
}

impl Wire for Heard {
    fn put(&self, out: &mut Vec<u8>) {
        self.listener.put(out);
        self.vibration.frequency().put(out);
        u8::from(self.vibration == Vibration::ProjectileLand).put(out);
        for v in self.position {
            v.put(out);
        }
        self.distance.put(out);
        self.cause.clone().put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        let listener = u32::take(input)?;
        let frequency = u8::take(input)?;
        let lands = u8::take(input)? != 0;
        // Landing and a projectile that lands share a frequency.
        let vibration = Vibration::ALL
            .into_iter()
            .find(|v| v.frequency() == frequency && (*v == Vibration::ProjectileLand) == lands)?;
        Some(Self {
            listener,
            vibration,
            position: [f64::take(input)?, f64::take(input)?, f64::take(input)?],
            distance: f64::take(input)?,
            cause: Wire::take(input)?,
        })
    }
}
