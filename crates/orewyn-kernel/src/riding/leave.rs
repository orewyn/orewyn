//! Getting off, and where a rider stands afterwards.

use orewyn_shared::world::physics::Aabb;

use super::Hull;
use crate::kernel::events::wire::Change;
use crate::kernel::movement::Loaded;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::block_of;
use crate::kernel::worlds::ClientOp;
use crate::model::{DismountReason, Ride};

/// The width and height of a player who gets off.
const RIDER: [f64; 2] = [0.6, 1.8];

impl State {
    /// `rider` gets off and is put beside the vehicle, or on top of it where there is no floor
    /// beside it.
    pub(crate) fn get_off(&mut self, rider: EntityId, why: DismountReason) {
        let Some(vehicle) = self.entities.riding.vehicle_of(rider) else {
            return;
        };
        let hull = self.entities.riding.hull(vehicle);
        if self.entities.all.contains_key(&rider) {
            // ponytail: a mob gets off on top of the vehicle. Upgrade path: the dismount
            // spots of vanilla's entities.
            let top = hull.map(|h| [h.position[0], h.position[1] + h.height, h.position[2]]);
            return self.unseat_mob(rider, top);
        }
        if self.chunked(rider).is_some() {
            self.entities.riding.dismount(rider);
            if let Some(h) = hull {
                let [x, y, z] = h.position;
                self.move_chunked(rider, [x, y + h.height, z], None);
            }
            return;
        }
        self.unseat_player(rider, why);
        self.forget_fall(rider);
        let (Some(hull), Some(at)) = (hull, self.activity.positions.get(&rider).copied()) else {
            return;
        };
        let position = self.dismount_spot(rider, hull, at.yaw);
        self.apply_client(
            rider,
            ClientOp::Teleport {
                position,
                rotation: [at.yaw, at.pitch],
            },
        );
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
        if let Some(ride) = ride {
            self.report(rider, Change::Dismount(ride, why));
        }
    }

    fn dismount_spot(&self, rider: EntityId, hull: Hull, yaw: f32) -> [f64; 3] {
        let [x, y, z] = hull.position;
        let top = [x, y + hull.height, z];
        let world = self.members.get(&rider).and_then(|w| self.chunks.get(w));
        let Some(physics) = world.and_then(|c| c.providers.physics.clone()) else {
            return top;
        };
        let blocks: Loaded<'_> = self.loaded(rider);
        let beside = escape(hull.width * std::f64::consts::SQRT_2, yaw);
        let [tx, tz] = [x + beside[0], z + beside[1]];
        let level = (y + hull.height).floor();
        // As vanilla: nobody is put into water.
        let under = block_of([tx, level - 1.0, tz]);
        if physics.water_height(&blocks, under.into()).is_some() {
            return top;
        }
        // Floors: the block at the level of the rim and the one below it.
        [level, level - 1.0]
            .into_iter()
            .flat_map(|floor| [floor + 1.0, floor])
            .map(|feet| [tx, feet, tz])
            .find(|&spot| {
                let body = Aabb::of_entity(spot.into(), RIDER[0], RIDER[1]);
                let under =
                    Aabb::of_entity([spot[0], spot[1] - 0.05, spot[2]].into(), RIDER[0], 0.05);
                physics.is_free(&blocks, body) && !physics.is_free(&blocks, under)
            })
            .unwrap_or(top)
    }
}

/// How far along x and z a rider that looks by `yaw` must go to be clear of a vehicle `width` wide.
fn escape(width: f64, yaw: f32) -> [f64; 2] {
    let distance = (width + RIDER[0] + 1.0e-5) / 2.0;
    let yaw = f64::from(yaw).to_radians();
    let [dx, dz] = [-yaw.sin(), yaw.cos()];
    let scale = dx.abs().max(dz.abs());
    [dx * distance / scale, dz * distance / scale]
}
