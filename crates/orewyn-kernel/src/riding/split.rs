//! How the seats split by world: a vehicle and its riders are in one world.

use super::Riding;
use crate::kernel::split::{Part, Split};

impl Split for Riding {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            riders,
            seats,
            hulls,
            labels,
            reins,
            dashes,
            unspawned,
            changed,
        } = self;
        Self {
            riders: riders.split(part),
            seats: seats.split(part),
            hulls: hulls.split(part),
            labels: labels.split(part),
            reins: reins.split(part),
            dashes: dashes.split(part),
            unspawned: unspawned.split(part),
            changed: changed.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            riders,
            seats,
            hulls,
            labels,
            reins,
            dashes,
            unspawned,
            changed,
        } = other;
        self.riders.join(riders);
        self.seats.join(seats);
        self.hulls.join(hulls);
        self.labels.join(labels);
        self.reins.join(reins);
        self.dashes.join(dashes);
        self.unspawned.join(unspawned);
        self.changed.join(changed);
    }
}
