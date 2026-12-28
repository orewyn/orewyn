//! Who rides what, as plugins read it by UUID
//! ([ADR-2524](../../../../../docs/adr/ADR-2524-plugins-read-who-rides-what.md)).

use std::fmt::Write as _;
use std::sync::Arc;

use uuid::Uuid;

use super::super::table::Writer;
use super::super::{Worlds, lock_err};

/// Where a player or an entity is, what it rides and who rides it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seating {
    /// The ID of its world.
    pub world: String,
    /// What it rides.
    pub vehicle: Option<Uuid>,
    /// Who rides it, in seat order.
    pub riders: Vec<Uuid>,
}

/// The seating of each player and entity.
pub(crate) type Seatings = imbl::OrdMap<Uuid, Arc<Seating>>;

impl Seating {
    /// The lines `world=`, `vehicle=` and `riders=`, the last two only when there is one.
    fn to_text(&self) -> String {
        let mut text = format!("world={}", self.world);
        if let Some(vehicle) = self.vehicle {
            let _ = write!(text, "\nvehicle={vehicle}");
        }
        if !self.riders.is_empty() {
            let riders: Vec<String> = self.riders.iter().map(Uuid::to_string).collect();
            let _ = write!(text, "\nriders={}", riders.join(","));
        }
        text
    }
}

impl Worlds {
    /// Says that a plugin imports `riding` of `host:entities/any`, so that the kernel
    /// publishes the seatings from now on.
    pub fn want_seatings(&self) {
        self.named.seatings.want();
    }

    pub(crate) fn wants_seatings(&self) -> bool {
        self.named.seatings.is_wanted()
    }

    /// Changes what plugins read of who rides what.
    pub(crate) fn update_seatings(&self, change: impl FnOnce(&mut Writer<'_, Seatings>)) {
        if let Ok(mut held) = self.named.seatings.of.write() {
            change(&mut held);
        }
    }

    /// The seating of the player or entity with a UUID as text, as the last tick left it.
    /// Empty when nobody has the UUID.
    ///
    /// # Errors
    ///
    /// A poisoned lock.
    pub fn seating_text(&self, uuid: Uuid) -> Result<String, String> {
        let seatings = self.named.seatings.of.read().map_err(|_| lock_err())?;
        Ok(seatings.get(&uuid).map(|s| s.to_text()).unwrap_or_default())
    }
}
