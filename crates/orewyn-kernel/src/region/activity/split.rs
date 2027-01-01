//! How the positions and active sections split by world.

use super::Activity;
use crate::kernel::split::{Part, Split};

impl Split for Activity {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            positions,
            circuits,
            kept,
            footprints,
            revision,
            active,
            columns,
            dirty,
            simulation_distance,
        } = self;
        Self {
            positions: positions.split(part),
            circuits: circuits.split(part),
            kept: kept.split(part),
            footprints: footprints.split(part),
            revision: *revision,
            active: active.split(part),
            columns: columns.split(part),
            dirty: *dirty,
            simulation_distance: *simulation_distance,
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            positions,
            circuits,
            kept,
            footprints,
            revision,
            active,
            columns,
            dirty,
            simulation_distance: _simulation_distance,
        } = other;
        self.positions.join(positions);
        self.circuits.join(circuits);
        self.kept.join(kept);
        self.footprints.join(footprints);
        self.revision = self.revision.max(revision);
        self.active.join(active);
        self.columns.join(columns);
        self.dirty |= dirty;
    }
}
