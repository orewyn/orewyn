//! What the cycle keeps of a mob that it spawns.

use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::spawning::{Group, NewMob, Spawning};

use super::cycle::Run;
use super::data::{Entry, Kind};
use super::looks::roll;
use super::tally::cost;
use crate::vanilla::worldgen::math::java::d2i;

impl Run<'_> {
    /// The spawn cost of the entry; a plugin's rule has none.
    pub(super) fn cost(&self, entry: Entry, pos: [i32; 3]) -> Option<(f64, f64)> {
        let vanilla = entry.rule.is_none();
        vanilla
            .then(|| cost(self.spawning, self.view, entry.kind, pos))
            .flatten()
    }

    pub(super) fn fresh_overlaps(&self, kind: &Kind, feet: [f64; 3]) -> bool {
        let body = Aabb::of_entity(feet.into(), kind.width, kind.height);
        self.fresh.iter().any(|b| b.intersects(&body))
    }

    pub(super) fn spawn(
        &mut self,
        kind: &Kind,
        entry: Entry,
        cost: Option<(f64, f64)>,
        feet: [f64; 3],
        yaw: f32,
        group: &mut Group,
    ) {
        let rule = entry.rule.and_then(|r| self.cycle.rules.get(r).copied());
        let category = rule.map_or(kind.category, |r| r.category);
        self.fresh
            .push(Aabb::of_entity(feet.into(), kind.width, kind.height));
        self.tally.add(category, cost, feet);
        let looks = entry.rule.is_none().then(|| {
            let roll = roll(self.cycle, feet);
            let block = feet.map(|c| d2i(c.floor()));
            self.spawning
                .looks(self.view, &kind.name, block.into(), roll, group)
        });
        self.spawned.push(NewMob {
            kind: kind.name.clone(),
            position: feet.into(),
            yaw,
            width: kind.width,
            height: kind.height,
            rule: entry.rule,
            looks,
        });
    }
}
