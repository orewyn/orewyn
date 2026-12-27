//! Which chunks a set of tickets needs, and to which status.
//!
//! A ticketed chunk wants `full`. Each generation step may read the chunks around it at some
//! status, so those chunks are required too, down the steps, as vanilla loads the chunks around
//! a chunk that it generates. The kernel decides this from the plan that the generator gave; the
//! generator never loads a chunk itself.

use std::collections::BTreeMap;

use orewyn_shared::world::provider::WorldCtx;
use orewyn_shared::world::{ChunkPos, Status, StatusPlan};

use super::Providers;

/// How a chunk is brought up to `full`: the generator plan, and whether a lighting step follows.
#[derive(Debug, Clone)]
pub(crate) struct Pipeline {
    /// The generator's plan; `None` for a world with no generator.
    pub plan: Option<StatusPlan>,
    /// Whether a lighting provider runs after generation; it reads the 3 by 3 chunks around.
    pub lighting: bool,
    /// Whether the generator's new chunks come with animals.
    pub animals: bool,
}

impl Pipeline {
    /// The pipeline that the providers of a world make.
    pub fn new(providers: &Providers, ctx: &WorldCtx) -> Self {
        let generator = providers.generator.as_ref();
        Self {
            plan: generator.map(|g| g.plan(ctx)),
            lighting: providers.lighting.is_some(),
            animals: generator.is_some_and(|g| g.animals(ctx)),
        }
    }

    /// The status that the chunks around a chunk reach before it is finished and lit, `empty`
    /// with no generator.
    pub fn generated(&self) -> Status {
        self.plan.as_ref().map_or(Status::Empty, StatusPlan::shared)
    }

    /// Whether a step of the plan writes its neighbours.
    pub fn writes(&self) -> bool {
        self.plan.iter().any(|p| p.steps().iter().any(|s| s.writes))
    }

    /// The status that a request for `wanted` really ends at: the status of the first step that
    /// reaches it. Statuses above the last step (`light`, `full`) stay as they are.
    pub fn round_up(&self, wanted: Status) -> Status {
        let Some(plan) = &self.plan else {
            return wanted;
        };
        plan.steps()
            .iter()
            .map(|s| s.status)
            .find(|s| *s >= wanted)
            .unwrap_or(wanted)
    }

    /// The neighbours that taking a chunk to `status` reads: radius and needed status.
    fn reads(&self, status: Status) -> Vec<(u8, Status)> {
        let mut out: Vec<(u8, Status)> = self
            .plan
            .iter()
            .flat_map(|p| p.steps().iter())
            .filter(|s| s.status <= status && s.radius > 0)
            .map(|s| (s.radius, s.needs))
            .collect();
        // A chunk is not served while a chunk around it can still write into it.
        let around = self.lighting || self.writes();
        if around && status > self.generated() && self.generated() > Status::Empty {
            out.push((1, self.generated()));
        }
        out
    }
}

/// The status that each chunk must reach, for these ticketed chunks.
pub(crate) fn required(
    pipeline: &Pipeline,
    ticketed: impl IntoIterator<Item = ChunkPos>,
) -> BTreeMap<ChunkPos, Status> {
    let mut need: BTreeMap<ChunkPos, Status> = BTreeMap::new();
    let mut work: Vec<(ChunkPos, Status)> =
        ticketed.into_iter().map(|p| (p, Status::Full)).collect();
    while let Some((pos, wanted)) = work.pop() {
        let wanted = pipeline.round_up(wanted);
        if need.get(&pos).is_some_and(|have| *have >= wanted) {
            continue;
        }
        need.insert(pos, wanted);
        for (radius, status) in pipeline.reads(wanted) {
            let r = i32::from(radius);
            for dz in -r..=r {
                for dx in -r..=r {
                    if (dx, dz) != (0, 0) {
                        let q = ChunkPos {
                            x: pos.x + dx,
                            z: pos.z + dz,
                        };
                        work.push((q, status));
                    }
                }
            }
        }
    }
    need
}
