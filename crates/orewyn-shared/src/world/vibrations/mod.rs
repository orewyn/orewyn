//! What a plugin tells `host:vibrations/listen` and what it hears back, with their byte
//! forms. A vibration is what vanilla's sculk sensor, shrieker, warden and allay listen
//! for.

use crate::world::Vec3;
use alloc::string::String;
use alloc::vec::Vec;

mod wire;

use crate::world::BlockPos;

/// The most listeners that one plugin has.
pub const MAX_LISTENERS: usize = 4096;

/// The farthest a listener hears, in blocks: twice as far as a warden.
pub const MAX_LISTEN_RANGE: u8 = 32;

/// The most vibrations that one plugin makes in one tick.
pub const MAX_EMITTED: usize = 1024;

/// Where a listener is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ear {
    /// In a block: it hears from the block's centre, as a sculk sensor does.
    Block(BlockPos),
    /// In the head of an entity that the plugin spawned in the world, by its number.
    Mob(u32),
}

/// One listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listener {
    /// The plugin's number for it: a listener with a number in use replaces the other.
    pub id: u32,
    /// Where it is.
    pub ear: Ear,
    /// How many blocks far it hears, 1 to [`MAX_LISTEN_RANGE`].
    pub range: u8,
    /// Whether a player who sneaks past it earns `avoid_vibration`, as past vanilla's
    /// sculk sensor and warden, and not past its shrieker and allay.
    pub avoidable: bool,
}

impl Listener {
    /// A listener in a block with the range of a sculk sensor.
    #[must_use]
    pub const fn block(id: u32, position: BlockPos) -> Self {
        Self {
            id,
            ear: Ear::Block(position),
            range: 8,
            avoidable: true,
        }
    }

    /// A listener in a mob with the range of a warden.
    #[must_use]
    pub const fn mob(id: u32, number: u32) -> Self {
        Self {
            id,
            ear: Ear::Mob(number),
            range: 16,
            avoidable: true,
        }
    }

    /// The listener as a sculk shrieker or an allay: whoever sneaks past it earns nothing.
    #[must_use]
    pub const fn unavoidable(mut self) -> Self {
        self.avoidable = false;
        self
    }
}

/// What made a vibration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vibration {
    /// A step on the ground.
    Step,
    /// A landing after a jump or a fall.
    HitGround,
    /// A projectile was shot.
    ProjectileShoot,
    /// A projectile hit something.
    ProjectileLand,
    /// A player glides with an elytra.
    ElytraGlide,
    /// A chest, a barrel, a shulker box or an ender chest was opened.
    ContainerOpen,
    /// A block was broken.
    BlockDestroy,
    /// A block was placed.
    BlockPlace,
    /// Someone teleported.
    Teleport,
}

impl Vibration {
    /// Every kind, in the order of the frequencies.
    pub const ALL: [Self; 9] = [
        Self::Step,
        Self::HitGround,
        Self::ProjectileLand,
        Self::ProjectileShoot,
        Self::ElytraGlide,
        Self::ContainerOpen,
        Self::BlockDestroy,
        Self::BlockPlace,
        Self::Teleport,
    ];

    /// Vanilla's frequency, 1 to 15: the signal of a calibrated sculk sensor.
    #[must_use]
    pub const fn frequency(self) -> u8 {
        match self {
            Self::Step => 1,
            Self::HitGround | Self::ProjectileLand => 2,
            Self::ProjectileShoot => 3,
            Self::ElytraGlide => 4,
            Self::ContainerOpen => 10,
            Self::BlockDestroy => 12,
            Self::BlockPlace => 13,
            Self::Teleport => 14,
        }
    }

    /// Whether whoever sneaks makes none, as vanilla's `ignore_vibrations_sneaking` says.
    #[must_use]
    pub const fn hushed_by_sneaking(self) -> bool {
        matches!(self, Self::Step | Self::HitGround | Self::ProjectileShoot)
    }
}

/// Who caused a vibration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cause {
    /// The UUID of the player or the entity.
    pub uuid: u128,
    /// The entity type without `minecraft:`. It is `player` for a player.
    pub kind: String,
    /// The number, when the plugin that listens spawned it.
    pub number: Option<u32>,
}

/// A vibration that a plugin makes with `host:vibrations/emit`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Emitted {
    /// What made it.
    pub vibration: Vibration,
    /// Where it was made.
    pub position: Vec3,
    /// The UUID of the player or the entity who caused it, if anyone did.
    pub by: Option<u128>,
}

/// A vibration that reached a listener.
#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    /// The number of the listener.
    pub listener: u32,
    /// What made it.
    pub vibration: Vibration,
    /// Where it was made.
    pub position: Vec3,
    /// How far that is from the listener, in blocks. It travelled one block each tick.
    pub distance: f64,
    /// Who caused it, when someone did. A projectile's is whoever shot it.
    pub cause: Option<Cause>,
}

/// The bytes of a list of listeners.
#[must_use]
pub fn encode_listeners(listeners: &[Listener]) -> Vec<u8> {
    crate::world::db::encode(&Vec::from(listeners))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::db::{decode, encode};

    #[test]
    fn listeners_and_what_they_hear_round_trip() {
        let listeners = Vec::from([
            Listener::block(1, BlockPos::new(-3, 64, 9)),
            Listener::mob(2, 7),
            Listener::block(3, BlockPos::new(0, 0, 0)).unavoidable(),
            Listener::mob(4, 7).unavoidable(),
        ]);
        assert_eq!(decode(&encode_listeners(&listeners)), Some(listeners));
        let heard = Vec::from(Vibration::ALL.map(|vibration| Heard {
            listener: 3,
            vibration,
            position: Vec3::new(0.5, -64.0, 2.0),
            distance: 4.5,
            cause: Some(Cause {
                uuid: 1 << 100,
                kind: "player".into(),
                number: None,
            }),
        }));
        assert_eq!(decode(&encode(&heard)), Some(heard));
        let emitted = Vec::from([Emitted {
            vibration: Vibration::Teleport,
            position: Vec3::new(1.0, 2.0, 3.0),
            by: Some(7),
        }]);
        assert_eq!(decode(&encode(&emitted)), Some(emitted));
    }
}
