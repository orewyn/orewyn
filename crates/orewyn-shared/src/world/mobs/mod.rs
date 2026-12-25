//! What a plugin asks of `host:entities/write.drive`, with its byte form.

use crate::world::physics::Drive;

mod fuse;
mod life;
mod monster;
mod native;
mod tame;
mod wire;

pub use fuse::Fuse;
pub use life::Life;
pub use monster::{DOOR_BREAKS_IN, DoorStrike, Monster};
pub use native::{
    Curl, Graze, Jet, MobAction, MobForage, MobHive, MobMind, MobPeer, MobPlayer, MobSenses,
    MobSurroundings, MobWorld, NativeMobs,
};
pub use tame::Tame;

/// The largest size of `side`, `ahead`, `speed` and `flight` of a [`Drive`] that a plugin sends.
/// Vanilla's mobs stay under 1; the bound keeps the collision sweep of one tick small.
pub const MAX_DRIVE: f32 = 4.0;

/// What steers one mob of a plugin, until the next one for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MobDrive {
    /// The mob: an entity that the plugin spawned in the world of the call.
    pub number: u32,
    /// Where it faces, in degrees; 0 looks towards positive z.
    pub yaw: f32,
    /// The inputs, speed and jump.
    pub drive: Drive,
}

impl MobDrive {
    /// Whether every number is one that a mob can have.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let Drive {
            side,
            ahead,
            speed,
            flight,
            ..
        } = self.drive;
        let flight = flight.unwrap_or(0.0);
        self.yaw.is_finite()
            && [side, ahead, speed, flight]
                .iter()
                .all(|v| v.abs() <= MAX_DRIVE)
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::*;
    use crate::world::db::{decode, encode};

    fn drive() -> MobDrive {
        MobDrive {
            number: 7,
            yaw: -90.0,
            drive: Drive {
                side: 0.5,
                ahead: 0.25,
                speed: 0.25,
                jump: true,
                floats: false,
                flight: Some(-0.25),
            },
        }
    }

    #[test]
    fn a_drive_round_trips() {
        let all = Vec::from([drive()]);
        assert_eq!(decode(&encode(&all)), Some(all));
    }

    #[test]
    fn a_drive_that_no_mob_has_is_not_valid() {
        assert!(drive().is_valid());
        for wrong in [f32::NAN, f32::INFINITY, MAX_DRIVE + 1.0] {
            let mut d = drive();
            d.drive.speed = wrong;
            assert!(!d.is_valid(), "{wrong}");
        }
        let mut d = drive();
        d.drive.flight = Some(f32::NAN);
        assert!(!d.is_valid());
        let mut d = drive();
        d.yaw = f32::NAN;
        assert!(!d.is_valid());
    }
}
