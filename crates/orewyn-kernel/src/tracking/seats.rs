//! Tells the clients who rides what.

use std::collections::BTreeSet;

use crate::model::Tracked;

use super::deliver::Reseat;
use super::outbox::Outbox;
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
            // A mob carries entities; players and entities also sit on seats.
            let entities = self.entities.all.get(&vehicle);
            let entities = entities.map_or(&[][..], |e| e.riders.as_slice());
            let mut riders = entities.to_vec();
            let seated = self.entities.riding.riders(vehicle);
            riders.extend(seated.iter().filter(|r| !entities.contains(r)));
            // Nobody watches their own player, but its client draws what rides it.
            let own = self.members.contains_key(&vehicle).then_some(&vehicle);
            for client in tracker.watchers(vehicle).iter().chain(own) {
                let due = changed.contains(&vehicle)
                    || reseat.get(&vehicle).is_some_and(|c| c.contains(client));
                if due {
                    let passengers = Tracked::Passengers {
                        vehicle: (vehicle != *client).then_some(vehicle.0),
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
