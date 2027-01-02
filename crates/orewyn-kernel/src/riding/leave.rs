//! Getting off, and where a rider stands afterwards.

use crate::kernel::events::wire::Change;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;
use crate::model::{DismountReason, Ride};

impl State {
    /// `rider` gets off and is put where vanilla puts one that leaves such a vehicle.
    pub(crate) fn get_off(&mut self, rider: EntityId, why: DismountReason) {
        let Some(vehicle) = self.entities.riding.vehicle_of(rider) else {
            return;
        };
        let hull = self.entities.riding.hull(vehicle);
        if self.entities.all.contains_key(&rider) {
            let spot = hull.map(|h| self.dismount_spot(rider, vehicle, h));
            return self.unseat_mob(rider, spot);
        }
        if self.chunked(rider).is_some() {
            self.entities.riding.dismount(rider);
            if let Some(h) = hull {
                let [x, y, z] = h.position;
                self.move_chunked(rider, [x, y + h.height, z], None);
            }
            return;
        }
        // Asked first: the rule reads what the rider sits on.
        let spot = hull.map(|h| self.dismount_spot(rider, vehicle, h));
        self.unseat_player(rider, why);
        self.forget_fall(rider);
        let (Some(position), Some(at)) = (spot, self.activity.positions.get(&rider).copied())
        else {
            return;
        };
        self.apply_client(
            rider,
            ClientOp::Teleport {
                position,
                rotation: [at.yaw, at.pitch],
            },
        );
    }

    /// Takes an entity off the entity that it rides, and puts it where vanilla does.
    pub(super) fn get_off_mount(&mut self, rider: EntityId) {
        let vehicle = self.entities.all.get(&rider).and_then(|e| e.vehicle);
        let spot = vehicle.and_then(|v| Some(self.dismount_spot(rider, v, self.hull_of(v)?)));
        self.entities.get_off(rider);
        if let (Some(spot), Some(e)) = (spot, self.entities.all.get_mut(&rider)) {
            e.position = spot;
        }
    }

    /// What `rider` sits on.
    pub(crate) fn ride_of(&self, rider: EntityId) -> Option<Ride> {
        let riding = &self.entities.riding;
        let vehicle = riding.vehicle_of(rider)?;
        // An entity is named by itself, a boat by its label and a player by its account.
        let entity = self.entities.all.get(&vehicle);
        let named = entity.and_then(|e| Some((e.kind.info()?.name, e.uuid)));
        let player = self.members.contains_key(&vehicle);
        let (kind, uuid) = match named {
            Some((name, uuid)) => (format!("minecraft:{name}"), uuid),
            None if player => ("minecraft:player".to_owned(), self.uuid_of(vehicle)?),
            None => riding
                .label(vehicle)
                .map(|(kind, uuid)| (format!("minecraft:{kind}"), uuid))?,
        };
        Some(Ride {
            kind,
            uuid,
            position: riding.hull(vehicle)?.position,
            // Nobody steers a player, a minecart or a placed entity.
            steering: !player
                && self.tracking.cart_world(vehicle).is_none()
                && self.tracking.placed_of(vehicle).is_none()
                && riding.riders(vehicle).first() == Some(&rider)
                && self.has_steering_item(rider, vehicle)
                && self
                    .mount_of(vehicle)
                    .is_none_or(|m| self.is_saddled(vehicle, &m)),
        })
    }

    /// Takes a player out of its seat, and tells the plugins why.
    pub(crate) fn unseat_player(&mut self, rider: EntityId, why: DismountReason) {
        let ride = self.ride_of(rider);
        if self.entities.riding.dismount(rider).is_none() {
            return;
        }
        self.actions.ride_held.remove(&rider);
        // So that its file does not keep a vehicle that its chunk saves again.
        self.health.due.extend(self.uuid_of(rider));
        if let Some(ride) = ride {
            self.report(rider, Change::Dismount(ride, why));
        }
    }
}
