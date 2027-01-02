//! Which seat a rider has on a vehicle, and the minecarts and boats that sit themselves. None of those
//! is an entity of the store: each lives with its chunk
//! ([ADR-2734](../../../../docs/adr/ADR-2734-selectors-and-riding-reach-chunk-entities.md)).

use super::Hull;
use super::points::{self, Build, Carrier, Seat};
use crate::kernel::entities::camel;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The width and height of a player.
pub(super) const PLAYER: [f64; 2] = [0.6, 1.8];

impl State {
    /// Where the feet of `rider` are on `vehicle`, whose foot is where `hull` says.
    pub(crate) fn seat_feet(&self, vehicle: EntityId, rider: EntityId, hull: Hull) -> [f64; 3] {
        let riders = self.passengers(vehicle);
        let seat = Seat {
            index: riders.clone().position(|r| r == rider).unwrap_or(0),
            aboard: riders.count(),
        };
        let (carrier, yaw) = self.carrier(vehicle, hull);
        let [x, y, z] = points::feet(carrier, self.build_of(rider), seat, yaw);
        let [vx, vy, vz] = hull.position;
        [vx + x, vy + y, vz + z]
    }

    /// Who sits on `vehicle`, as clients are told: the entities that ride it first, then
    /// who sits on it.
    pub(crate) fn passengers(
        &self,
        vehicle: EntityId,
    ) -> impl Iterator<Item = EntityId> + Clone + '_ {
        let entity = self.entities.all.get(&vehicle);
        let mounted = entity.map_or(&[][..], |e| e.riders.as_slice());
        let seated = self.entities.riding.riders(vehicle);
        let seated = seated.iter().filter(move |r| !mounted.contains(r));
        mounted.iter().chain(seated).copied()
    }

    /// What `vehicle` is to its riders, and where it looks.
    fn carrier(&self, vehicle: EntityId, hull: Hull) -> (Carrier<'static>, f32) {
        if let Some(e) = self.entities.all.get(&vehicle) {
            let yaw = e.rotation[0];
            let camel = e
                .kind
                .info()
                .is_some_and(|k| matches!(k.name, "camel" | "camel_husk"));
            if camel {
                let carrier = Carrier::Camel {
                    baby: e.life.is_baby(),
                    sits: camel::sits(e),
                };
                return (carrier, yaw);
            }
            if let Some(build) = self.build_of(vehicle) {
                return (Carrier::Body(build), yaw);
            }
        }
        if let Some((world, number)) = self.tracking.boat_world(vehicle) {
            let chunks = self.chunks.get(&world);
            if let Some(boat) = chunks.and_then(|c| c.boats.get(number)) {
                let carrier = Carrier::Boat {
                    raft: boat.kind.is_raft(),
                    chest: boat.kind.has_chest(),
                };
                return (carrier, boat.yaw);
            }
        }
        if self.tracking.cart_world(vehicle).is_some() {
            return (Carrier::Minecart, 0.0);
        }
        let build = self.build_of(vehicle).unwrap_or(Build {
            name: "",
            baby: false,
            scale: 1.0,
            width: hull.width,
            height: hull.height,
        });
        (Carrier::Body(build), 0.0)
    }

    /// A player or an entity as the seats need it.
    pub(super) fn build_of(&self, id: EntityId) -> Option<Build<'static>> {
        if self.members.contains_key(&id) {
            return Some(Build {
                name: "player",
                baby: false,
                scale: 1.0,
                width: PLAYER[0],
                height: PLAYER[1],
            });
        }
        let e = self.entities.all.get(&id)?;
        let baby = e.life.is_baby();
        let (width, height) = e.posed_size().unwrap_or_default();
        Some(Build {
            name: e.kind.info()?.name,
            baby,
            // Vanilla's age scale of the seats that have no row of their own for a baby.
            scale: if baby { 0.5 } else { f64::from(e.scale()) },
            width: f64::from(width),
            height: f64::from(height),
        })
    }

    /// Holds the minecarts and boats that sit on something, so that they do not move by
    /// themselves until the next call.
    pub(super) fn hold_seated(&mut self) {
        let riding = &self.entities.riding;
        let seated: Vec<EntityId> = riding
            .vehicles()
            .flat_map(|v| riding.riders(v).iter().copied())
            .collect();
        let tracked = &self.tracking;
        let carts: Vec<_> = seated
            .iter()
            .filter_map(|&r| tracked.cart_world(r))
            .collect();
        let boats: Vec<_> = seated
            .iter()
            .filter_map(|&r| tracked.boat_world(r))
            .collect();
        for (world, chunks) in &mut self.chunks {
            let of_world = |all: &[(String, u64)]| {
                let found = all.iter().filter(|(w, _)| w == world);
                found.map(|&(_, number)| number).collect()
            };
            chunks.carts.held = of_world(&carts);
            chunks.boats.held = of_world(&boats);
        }
    }
}
