//! How the entities split by world.

use super::{Entities, Paces};
use crate::kernel::split::{Part, Split, rows};

impl Split for Entities {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            // Moved first, into the part: `Part::has` asks them which rows leave.
            all: _all,
            tags,
            clicks,
            notes,
            shots,
            owned,
            // What a step cost on the workers, which stays as a measurement of the instance.
            paces: _paces,
            rides_changed,
            riding,
            knots,
            leashes_changed,
            awaited,
            leash_lengths,
            doors,
            drops,
            spawned,
        } = self;
        Self {
            all: super::table::Tables::default(),
            tags: tags.split(part),
            clicks: clicks.split(part),
            notes: notes.split(part),
            shots: shots.split(part),
            owned: owned.split(part),
            paces: Paces::default(),
            rides_changed: rows(rides_changed, |&vehicle| part.has(vehicle)),
            riding: riding.split(part),
            knots: knots.split(part),
            leashes_changed: leashes_changed.split(part),
            awaited: awaited.split(part),
            leash_lengths: leash_lengths.split(part),
            doors: doors.split(part),
            drops: drops.split(part),
            spawned: spawned.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            all,
            // copy: split and join each name every field, so that a new one needs both
            tags,
            clicks,
            notes,
            shots,
            owned,
            paces: _paces,
            rides_changed,
            riding,
            knots,
            leashes_changed,
            awaited,
            leash_lengths,
            doors,
            drops,
            spawned,
        } = other;
        self.all.join(all);
        self.tags.join(tags);
        self.clicks.join(clicks);
        self.notes.join(notes);
        self.shots.join(shots);
        self.owned.join(owned);
        self.rides_changed.extend(rides_changed);
        self.riding.join(riding);
        self.knots.join(knots);
        self.leashes_changed.join(leashes_changed);
        self.awaited.join(awaited);
        self.leash_lengths.join(leash_lengths);
        self.doors.join(doors);
        self.drops.join(drops);
        self.spawned.join(spawned);
    }
}
