//! How a hit shakes a boat or a cart and when it breaks it (`VehicleEntity.hurtServer`).

use crate::model::{Metadata, MetadataValue};

/// The indexes of the hurt time, hurt direction and damage in the entity data.
const HURT: u8 = 8;
const HURT_DIR: u8 = 9;
const DAMAGE: u8 = 10;
/// The damage above which a vehicle breaks.
const BREAKS_AT: f32 = 40.0;

/// What one blow did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Blow {
    /// It only shakes.
    Stays,
    /// A player in creative took it away, without its item.
    Discarded,
    /// Broken into its item.
    Destroyed,
}

/// The wobble of a vehicle.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Wobble {
    /// Ticks that the wobble of a hit lasts.
    pub hurt_time: i32,
    pub hurt_dir: i32,
    pub damage: f32,
    /// Whether the last tick changed what the clients show of it.
    pub changed: bool,
}

impl Default for Wobble {
    fn default() -> Self {
        Self {
            hurt_time: 0,
            hurt_dir: 1,
            damage: 0.0,
            changed: false,
        }
    }
}

impl Wobble {
    /// Takes a hit of `amount`; `creative` is a blow of a player in creative.
    pub(crate) fn hurt(&mut self, amount: f32, creative: bool) -> Blow {
        self.hurt_dir = -self.hurt_dir;
        self.hurt_time = 10;
        self.damage += amount * 10.0;
        self.changed = true;
        match (creative, self.damage > BREAKS_AT) {
            (true, _) => Blow::Discarded,
            (false, true) => Blow::Destroyed,
            (false, false) => Blow::Stays,
        }
    }

    /// One tick of fading.
    pub(crate) fn calm(&mut self) {
        if self.hurt_time > 0 {
            self.hurt_time -= 1;
            self.changed = true;
        }
        if self.damage > 0.0 {
            self.damage -= 1.0;
            self.changed = true;
        }
    }

    pub(crate) fn metadata(&self) -> [Metadata; 3] {
        [
            (HURT, MetadataValue::Int(self.hurt_time)),
            (HURT_DIR, MetadataValue::Int(self.hurt_dir)),
            (DAMAGE, MetadataValue::Float(self.damage)),
        ]
    }
}
