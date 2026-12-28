//! The byte forms of the listeners and of what they hear.

use crate::world::db::records;
use alloc::vec::Vec;

use super::{Cause, Ear, Heard, Listener, Vibration};
use crate::world::db::Wire;

impl Wire for Listener {
    fn put(&self, out: &mut Vec<u8>) {
        self.id.put(out);
        self.range.put(out);
        match self.ear {
            Ear::Block(position) => {
                0u8.put(out);
                <[i32; 3]>::from(position).put(out);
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
            0 => Ear::Block(<[i32; 3]>::take(input)?.into()),
            1 => Ear::Mob(u32::take(input)?),
            _ => return None,
        };
        Some(Self { id, ear, range })
    }
}

records! {
    Cause { uuid, kind, number }
}

impl Wire for Heard {
    fn put(&self, out: &mut Vec<u8>) {
        self.listener.put(out);
        self.vibration.frequency().put(out);
        (self.vibration == Vibration::ProjectileLand).put(out);
        self.position.put(out);
        self.distance.put(out);
        self.cause.put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        let listener = u32::take(input)?;
        let frequency = u8::take(input)?;
        let lands = bool::take(input)?;
        // Landing and a projectile that lands share a frequency.
        let vibration = Vibration::ALL
            .into_iter()
            .find(|v| v.frequency() == frequency && (*v == Vibration::ProjectileLand) == lands)?;
        Some(Self {
            listener,
            vibration,
            position: Wire::take(input)?,
            distance: f64::take(input)?,
            cause: Wire::take(input)?,
        })
    }
}
