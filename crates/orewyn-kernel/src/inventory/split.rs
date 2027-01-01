//! How what the kernel keeps about items splits by world.

use std::sync::Arc;

use super::Inventories;
use super::brewing::Stands;
use super::furnace::Furnaces;
use crate::kernel::split::{Part, Split};

impl Split for Furnaces {
    fn split(&mut self, part: &Part) -> Self {
        let Self { active } = self;
        Self {
            active: active.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self { active } = other;
        self.active.join(active);
    }
}

impl Split for Stands {
    // twin: a type of its own with a field of its own, which its pattern has to name
    fn split(&mut self, part: &Part) -> Self {
        let Self { active } = self;
        Self {
            active: active.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self { active } = other;
        self.active.join(active);
    }
}

impl Split for Inventories {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            data,
            maps,
            players,
            furnaces,
            stands,
            campfires,
            flow,
            asked,
        } = self;
        Self {
            // Read-only, so shared.
            data: Arc::clone(data),
            maps: maps.clone(),
            players: players.split(part),
            furnaces: furnaces.split(part),
            stands: stands.split(part),
            campfires: campfires.split(part),
            flow: flow.split(part),
            asked: asked.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            data: _data,
            maps: _maps,
            players,
            furnaces,
            stands,
            campfires,
            flow,
            asked,
        } = other;
        self.players.join(players);
        self.furnaces.join(furnaces);
        self.stands.join(stands);
        self.campfires.join(campfires);
        self.flow.join(flow);
        self.asked.join(asked);
    }
}
