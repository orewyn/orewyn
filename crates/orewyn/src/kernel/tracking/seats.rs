//! Tells the clients who rides what.

use std::collections::BTreeSet;

use crate::model::Tracked;

use super::deliver::{Outbox, Reseat};
use super::scene::Scene;
use crate::kernel::entity_tracking::Tracker;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Who rides what: to every viewer when it changed, else to those that just saw the vehicle
    /// or a rider.
    pub(super) fn seat(
        &self,
        scene: &Scene,
        tracker: &Tracker,
        changed: &BTreeSet<EntityId>,
        reseat: &Reseat,
        out: &mut Outbox,
    ) {
        let vehicles = changed.iter().chain(reseat.keys()).collect::<BTreeSet<_>>();
        for &vehicle in vehicles {
            if !scene.sources.contains_key(&vehicle) {
                continue;
            }
            let riders = match self.entities.all.get(&vehicle) {
                Some(e) => e.riders.as_slice(),
                None => self.entities.riding.riders(vehicle),
            };
            for client in tracker.watchers(vehicle) {
                let due = changed.contains(&vehicle)
                    || reseat.get(&vehicle).is_some_and(|c| c.contains(client));
                if due {
                    let passengers = Tracked::Passengers {
                        vehicle: vehicle.0,
                        // A client's own player is none of the entities that it was shown.
                        riders: riders
                            .iter()
                            .map(|r| (r != client).then_some(r.0))
                            .collect(),
                    };
                    out.then(*client, passengers);
                }
            }
        }
    }
}
