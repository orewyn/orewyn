//! The byte forms of the listeners and of what they hear.

use crate::world::db::records;
use alloc::vec::Vec;

use super::{Cause, Ear, Emitted, Heard, Listener, Vibration};
use crate::world::db::Wire;

/// Marks a listener that is not [`Listener::avoidable`] in the tag of its ear. The others
/// keep the bytes that plugins built before it write.
const UNAVOIDABLE: u8 = 2;

impl Wire for Listener {
    fn put(&self, out: &mut Vec<u8>) {
        self.id.put(out);
        self.range.put(out);
        let flag = if self.avoidable { 0 } else { UNAVOIDABLE };
        match self.ear {
            Ear::Block(position) => {
                flag.put(out);
                position.put(out);
            }
            Ear::Mob(number) => {
                (flag + 1).put(out);
                number.put(out);
            }
        }
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        let id = u32::take(input)?;
        let range = u8::take(input)?;
        let tag = u8::take(input)?;
        let avoidable = tag < UNAVOIDABLE;
        let ear = match tag % UNAVOIDABLE {
            _ if tag >= 2 * UNAVOIDABLE => return None,
            0 => Ear::Block(Wire::take(input)?),
            _ => Ear::Mob(u32::take(input)?),
        };
        Some(Self {
            id,
            ear,
            range,
            avoidable,
        })
    }
}

records! {
    Cause { uuid, kind, number }
    Emitted { vibration, position, by }
}

impl Wire for Vibration {
    fn put(&self, out: &mut Vec<u8>) {
        self.frequency().put(out);
        (*self == Self::ProjectileLand).put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        let frequency = u8::take(input)?;
        let lands = bool::take(input)?;
        // Landing and a projectile that lands share a frequency.
        Self::ALL
            .into_iter()
            .find(|v| v.frequency() == frequency && (*v == Self::ProjectileLand) == lands)
    }
}

impl Wire for Heard {
    fn put(&self, out: &mut Vec<u8>) {
        self.listener.put(out);
        self.vibration.put(out);
        self.position.put(out);
        self.distance.put(out);
        self.cause.put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        let listener = u32::take(input)?;
        let vibration = Vibration::take(input)?;
        Some(Self {
            listener,
            vibration,
            position: Wire::take(input)?,
            distance: f64::take(input)?,
            cause: Wire::take(input)?,
        })
    }
}
