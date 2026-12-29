//! How a mob that moves and falls heeds what plugins changed of its attributes.

use orewyn_shared::world::mobs::{FASTEST, NativeMobs};
use orewyn_shared::world::physics::Drive;

use crate::kernel::entities::Entity;
use crate::kernel::tick::State;

/// The `movement_speed` that `e` has of its own, else that of its type.
fn own_speed(e: &Entity, mobs: Option<&dyn NativeMobs>) -> Option<f64> {
    let own = e.attributes.map(|own| own.speed);
    own.or_else(|| mobs?.speed(e.kind.info()?.name).map(f64::from))
}

/// `speed` times `part`, as fast as any mob at most.
#[expect(clippy::cast_possible_truncation, reason = "at most 2")]
fn paced(speed: f32, part: f64) -> f32 {
    (f64::from(speed) * part).clamp(-FASTEST, FASTEST) as f32
}

impl Entity {
    /// Moves `drive` as fast as plugins made it: by the part that its `movement_speed`
    /// changed. A mob whose own speed nothing knows keeps what its mind chose.
    pub(crate) fn heed_speed(&self, drive: &mut Drive, mobs: Option<&dyn NativeMobs>) {
        if !self.has_changed("movement_speed") {
            return;
        }
        let Some(own) = own_speed(self, mobs).filter(|&own| own > 0.0) else {
            return;
        };
        let part = self.changed("movement_speed", own) / own;
        drive.speed = paced(drive.speed, part);
        drive.flight = drive.flight.map(|climb| paced(climb, part));
    }

    /// The `gravity` that a plugin gave it, if one did.
    pub(crate) fn heeded_gravity(&self) -> Option<f64> {
        self.has_changed("gravity")
            .then(|| self.changed("gravity", 0.08))
    }

    /// How many blocks more than vanilla's 3 it falls unhurt, and how many times the
    /// damage of a fall it takes.
    pub(crate) fn heeded_fall(&self) -> (f64, f32) {
        let safer = self.changed("safe_fall_distance", 3.0) - 3.0;
        #[expect(clippy::cast_possible_truncation, reason = "0 to 100")]
        let worse = self.changed("fall_damage_multiplier", 1.0) as f32;
        (safer, worse)
    }
}

impl State {
    /// The `movement_speed` that a mob has without what plugins changed.
    pub(super) fn own_speed(&self, e: &Entity) -> Option<f64> {
        let chunks = self.chunks.get(e.world());
        own_speed(e, chunks.and_then(|c| c.providers.mobs.as_deref()))
    }
}
