//! The records of a chunk as the points of the model, and back.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::poi::{Point, poi_type};

use super::chunk::{PoiChunk, PoiRecord, PoiSection};

impl PoiChunk {
    /// The points of a known type.
    pub fn points(&self) -> impl Iterator<Item = Point> {
        let records = self.sections.values().flat_map(PoiSection::records);
        records.filter_map(|r| {
            let kind = poi_type(&r.kind)?;
            Some(Point {
                pos: [r.pos.x, r.pos.y, r.pos.z],
                kind,
                free_tickets: r.free_tickets,
            })
        })
    }

    /// The tickets taken at the points that have any taken, as [`orewyn_shared::world::Chunk`]
    /// holds them.
    #[must_use]
    pub fn claims(&self) -> BTreeMap<BlockPos, i32> {
        self.points()
            .filter_map(|p| {
                let max = p.kind.max_tickets;
                let taken = max.saturating_sub(p.free_tickets).clamp(0, max);
                let [x, y, z] = p.pos;
                (taken > 0).then_some((BlockPos { x, y, z }, taken))
            })
            .collect()
    }

    /// Makes `points` the points of the known types, with their free tickets, and keeps every
    /// record of an unknown type. Returns whether anything changed. A section made here is not
    /// `valid`: vanilla then looks at its blocks itself.
    pub fn set_points(&mut self, points: &[Point]) -> bool {
        let before = self.clone();
        let wanted: BTreeSet<([i32; 3], &str)> =
            points.iter().map(|p| (p.pos, p.kind.id)).collect();
        for section in self.sections.values_mut() {
            section.records.retain(|_, r| {
                poi_type(&r.kind).is_none()
                    || wanted.contains(&([r.pos.x, r.pos.y, r.pos.z], r.kind.as_str()))
            });
        }
        for &Point {
            pos: [x, y, z],
            kind,
            free_tickets,
        } in points
        {
            let section = self.sections.entry(y.div_euclid(16)).or_default();
            section.insert(PoiRecord {
                pos: BlockPos { x, y, z },
                kind: kind.id.to_owned(),
                free_tickets,
            });
        }
        *self != before
    }
}
