//! The byte forms of a drive and of a read.

use crate::world::db::records;
use alloc::vec::Vec;

use super::{EntityMove, EntityPlace, MobDrive, MobState};
use crate::world::db::Wire;
use crate::world::physics::Drive;

impl Wire for MobDrive {
    fn put(&self, out: &mut Vec<u8>) {
        self.number.put(out);
        let d = &self.drive;
        [self.yaw, d.side, d.ahead, d.speed].put(out);
        [d.jump, d.floats, d.flight.is_some()].put(out);
        d.flight.unwrap_or(0.0).put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let number = u32::take(input)?;
        let [yaw, side, ahead, speed] = <[f32; 4]>::take(input)?;
        let [jump, floats, flies] = <[bool; 3]>::take(input)?;
        let flight = f32::take(input)?;
        Some(Self {
            number,
            yaw,
            drive: Drive {
                side,
                ahead,
                speed,
                jump,
                floats,
                flight: flies.then_some(flight),
            },
        })
    }
}

records! {
    EntityPlace { kind, position, rotation }
    EntityMove { number, position, rotation }
    MobState { number, kind, position, rotation, velocity, on_ground, health, components }
}
