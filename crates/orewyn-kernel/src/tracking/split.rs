//! How tracking splits by world. What the steps of a world read or write goes with it. What
//! only the tracking pass and the tick thread read stays with the whole.

use std::collections::{BTreeMap, BTreeSet};

use super::Tracking;
use crate::kernel::split::{Part, Split, rows};
use crate::kernel::store::EntityId;

/// The entity IDs of the rows of the worlds of `part`, in a map keyed by world.
fn rows_of<'a, K>(
    ids: &'a BTreeMap<(String, K), EntityId>,
    part: &'a Part,
) -> impl Iterator<Item = EntityId> + 'a {
    let rows = ids.iter().filter(|((world, _), _)| part.has_world(world));
    rows.map(|(_, &id)| id)
}

impl Tracking {
    /// The IDs that clients know what is no entity of a table by, in the worlds of `part`.
    pub(crate) fn shown_in(&self, part: &Part) -> BTreeSet<EntityId> {
        let mut ids: BTreeSet<EntityId> = self.npcs.ids_in(part).collect();
        for of_world in [&self.falls, &self.carts, &self.boats] {
            ids.extend(rows_of(of_world, part));
        }
        ids.extend(rows_of(&self.placed, part));
        ids
    }
}

impl Split for Tracking {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            trackers,
            // The tab list of the instance.
            tab: _tab,
            hidden,
            profiles,
            // What the pass last told, and the rules of the plugins.
            outlines: _outlines,
            // The same for the gear that plugins show.
            gear: _gear,
            disguises: _disguises,
            // What the pass last told.
            stances: _stances,
            falls,
            carts,
            boats,
            boats_seen,
            placed,
            npcs,
            bodies,
            // What the pass last told, and the icons that commands set.
            waypoints: _waypoints,
            statuses,
            builds,
        } = self;
        Self {
            trackers: trackers.split(part),
            hidden: hidden.split(part),
            profiles: profiles.split(part),
            falls: falls.split(part),
            carts: carts.split(part),
            boats: boats.split(part),
            boats_seen: boats_seen.split(part),
            placed: placed.split(part),
            npcs: npcs.split(part),
            bodies: bodies.split(part),
            statuses: rows(statuses, |(world, ..)| part.has_world(world)),
            builds: rows(builds, |(world, _)| part.has_world(world)),
            ..Self::default()
        }
    }

    fn join(&mut self, other: Self) {
        // copy: split and join each name every field, so that a new one needs both
        let Self {
            trackers,
            tab: _tab,
            hidden,
            profiles,
            outlines: _outlines,
            gear: _gear,
            disguises: _disguises,
            stances: _stances,
            falls,
            carts,
            boats,
            boats_seen,
            placed,
            npcs,
            bodies,
            waypoints: _waypoints,
            statuses,
            builds,
        } = other;
        self.trackers.join(trackers);
        self.hidden.join(hidden);
        self.profiles.join(profiles);
        self.falls.join(falls);
        self.carts.join(carts);
        self.boats.join(boats);
        BTreeMap::join(&mut self.boats_seen, boats_seen);
        self.placed.join(placed);
        self.npcs.join(npcs);
        self.bodies.join(bodies);
        self.statuses.extend(statuses);
        self.builds.extend(builds);
    }
}
