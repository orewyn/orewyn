//! The lightning rod that draws a strike, as vanilla's `ServerLevel.findLightningRod`.

use orewyn_shared::world::HeightmapKind;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::poi::{Occupancy, poi_type};
use orewyn_shared::world::spawning::SpawnView as _;

use super::world::WorldChunks;

/// How far a lightning rod draws a strike.
const RANGE: i32 = 128;

impl WorldChunks {
    /// The nearest rod within range of `center` that is the highest block of its column.
    pub(crate) fn lightning_rod(&self, center: Pos) -> Option<Pos> {
        let kind = poi_type("lightning_rod")?;
        let far = |p: Pos| {
            let square = |a: usize| i64::from(p[a] - center[a]).pow(2);
            square(0) + square(1) + square(2)
        };
        self.points_within(center, RANGE, &[kind], Occupancy::Any)
            .into_iter()
            .map(|p| p.pos)
            .filter(|&p| far(p) <= i64::from(RANGE).pow(2))
            .filter(|&[x, y, z]| self.surface(x, z, HeightmapKind::WorldSurface) == Some(y + 1))
            .min_by_key(|&p| far(p))
    }
}
