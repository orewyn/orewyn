//! The byte form of a drive.

use alloc::vec::Vec;

use super::MobDrive;
use crate::world::db::Wire;
use crate::world::physics::Drive;

impl Wire for MobDrive {
    fn put(&self, out: &mut Vec<u8>) {
        self.number.put(out);
        for v in [
            self.yaw,
            self.drive.side,
            self.drive.ahead,
            self.drive.speed,
        ] {
            v.to_bits().put(out);
        }
        u8::from(self.drive.jump).put(out);
        u8::from(self.drive.floats).put(out);
        u8::from(self.drive.flight.is_some()).put(out);
        self.drive.flight.unwrap_or(0.0).to_bits().put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let number = u32::take(input)?;
        let [yaw, side, ahead, speed] = [(); 4].map(|()| u32::take(input).map(f32::from_bits));
        let [jump, floats, flies] = [(); 3].map(|()| u8::take(input).map(|v| v != 0));
        let flight = f32::from_bits(u32::take(input)?);
        Some(Self {
            number,
            yaw: yaw?,
            drive: Drive {
                side: side?,
                ahead: ahead?,
                speed: speed?,
                jump: jump?,
                floats: floats?,
                flight: flies?.then_some(flight),
            },
        })
    }
}
