//! The byte forms of a drive and of a read.

use alloc::vec::Vec;

use super::{EntityMove, EntityPlace, MobDrive, MobState};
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

fn take_pose(input: &mut &[u8]) -> Option<([f64; 3], [f32; 2])> {
    let [x, y, z] = [(); 3].map(|()| f64::take(input));
    let [yaw, pitch] = [(); 2].map(|()| f32::take(input));
    Some(([x?, y?, z?], [yaw?, pitch?]))
}

fn put_pose(position: [f64; 3], rotation: [f32; 2], out: &mut Vec<u8>) {
    for v in position {
        v.put(out);
    }
    for v in rotation {
        v.put(out);
    }
}

impl Wire for EntityPlace {
    fn put(&self, out: &mut Vec<u8>) {
        self.kind.put(out);
        put_pose(self.position, self.rotation, out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let kind = Wire::take(input)?;
        let (position, rotation) = take_pose(input)?;
        Some(Self {
            kind,
            position,
            rotation,
        })
    }
}

impl Wire for EntityMove {
    fn put(&self, out: &mut Vec<u8>) {
        self.number.put(out);
        put_pose(self.position, self.rotation, out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let number = u32::take(input)?;
        let (position, rotation) = take_pose(input)?;
        Some(Self {
            number,
            position,
            rotation,
        })
    }
}

impl Wire for MobState {
    fn put(&self, out: &mut Vec<u8>) {
        self.number.put(out);
        self.kind.put(out);
        self.position.iter().for_each(|v| v.put(out));
        self.rotation.iter().for_each(|v| v.put(out));
        self.velocity.iter().for_each(|v| v.put(out));
        u8::from(self.on_ground).put(out);
        self.health.put(out);
        self.components.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let number = u32::take(input)?;
        let kind = Wire::take(input)?;
        let [x, y, z] = [(); 3].map(|()| f64::take(input));
        let [yaw, pitch] = [(); 2].map(|()| f32::take(input));
        let [vx, vy, vz] = [(); 3].map(|()| f64::take(input));
        Some(Self {
            number,
            kind,
            position: [x?, y?, z?],
            rotation: [yaw?, pitch?],
            velocity: [vx?, vy?, vz?],
            on_ground: u8::take(input)? != 0,
            health: Wire::take(input)?,
            components: Wire::take(input)?,
        })
    }
}
