//! What a plugin asks of `host:entities/write.drive`, with its byte form.

use crate::world::prelude::*;
use crate::world::{Rotation, Vec3};

use crate::world::physics::Drive;

mod action;
mod attributes;
mod combat;
mod contract;
mod fuse;
mod gesture;
mod items;
mod life;
mod looks;
mod monster;
mod mount;
mod native;
mod projectiles;
mod provider;
mod rules;
mod tame;
mod wire;

pub use action::{MobAction, are_item_names};
pub use attributes::{FASTEST, MobAttributes};
pub use combat::{
    MAX_HIT_DAMAGE, MAX_HIT_EFFECTS, MAX_SHOT_SPEED, MAX_SHOT_SPREAD, MIN_SHOT_DAMAGE, MOBS_NEAR,
    MobAttack, MobHit, MobNear, MobProjectile, MobShot, MobTarget,
};
pub use contract::{
    ListedMob, MobAnswer, MobBatch, MobHealth, MobSense, MobType, SpawnList, SpawnPlace,
};
pub use fuse::Fuse;
pub use gesture::MobGesture;
pub use items::{
    ANY_CLICK, ClickAnswer, EMPTY_HAND, GearSlot, ITEMS_RANGE, JUKEBOX_RANGE, MAX_TYPE_ITEMS,
    MOB_ITEMS, MobClick, MobItem, MobStack, NOTE_RANGE, SpawnGear,
};
pub use life::Life;
pub use looks::MobLooks;
pub use monster::{DOOR_BREAKS_IN, DoorStrike, Monster};
pub use mount::Mount;
pub use native::{
    Curl, Graze, Jet, MobForage, MobHive, MobMind, MobPeer, MobPlayer, MobSenses, MobSurroundings,
    MobWorld,
};
pub use projectiles::{ThrowBack, projectile_bit, projectile_set};
pub use provider::{NativeMobs, RemoteMobs};
pub use rules::{
    BodyArmor, Breeding, Brushing, Grazing, Healing, Laying, MobRules, Repair, Shearing, Taming,
    Worn,
};
pub use tame::{Tame, is_horse_kin};

/// The largest size of `side`, `ahead`, `speed` and `flight` of a [`Drive`] that a plugin sends.
/// Vanilla's mobs stay under 1. The bound keeps the collision sweep of one tick small.
pub const MAX_DRIVE: f32 = 4.0;

/// What `host:entities/read.entities` answers for one entity of a plugin, as the last tick
/// left it.
#[derive(Debug, Clone, PartialEq)]
pub struct MobState {
    /// The plugin's number for it.
    pub number: u32,
    /// Its type, without `minecraft:`.
    pub kind: String,
    /// Where it is.
    pub position: Vec3,
    /// Where it faces.
    pub rotation: Rotation,
    /// Its velocity, in blocks a tick.
    pub velocity: Vec3,
    /// Whether it stands on a block.
    pub on_ground: bool,
    /// Its health. `None` is for a type that has none.
    pub health: Option<f32>,
    /// Its components, by their IDs, each with its row.
    pub components: Vec<(String, Vec<u8>)>,
}

/// Where one entity of a plugin is, as `host:entities/read.places` answers it.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityPlace {
    /// Its type, without `minecraft:`.
    pub kind: String,
    /// Where it is.
    pub position: Vec3,
    /// Where it faces.
    pub rotation: Rotation,
}

/// One move of `host:entities/write.teleport-many`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntityMove {
    /// The plugin's number for the entity.
    pub number: u32,
    /// Where it goes.
    pub position: Vec3,
    /// Where it faces.
    pub rotation: Rotation,
}

/// What steers one mob of a plugin, until the next one for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MobDrive {
    /// The mob: an entity that the plugin spawned in the world of the call.
    pub number: u32,
    /// Where it faces, in degrees. The yaw 0 looks towards positive z.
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
