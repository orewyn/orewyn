//! Queries over the index, with vanilla's distances and filters.
//!
//! Results come chunk by chunk (z, then x, both ascending), then section by
//! section from the bottom, then by x, z and y in the section. Vanilla's order
//! inside a section follows Java hash sets and is not defined, so code must not
//! depend on it. No query allocates.

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::poi::poi_type;

use super::chunk::PoiRecord;
use super::index::PoiIndex;

/// Which points a query wants, by their tickets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occupancy {
    /// At least one ticket is free.
    HasSpace,
    /// At least one ticket is taken.
    IsOccupied,
    /// Every point.
    Any,
}

impl Occupancy {
    fn accepts(self, record: &PoiRecord) -> bool {
        match self {
            Self::HasSpace => record.free_tickets > 0,
            Self::IsOccupied => {
                poi_type(&record.kind).is_some_and(|t| record.free_tickets != t.max_tickets)
            }
            Self::Any => true,
        }
    }
}

/// The square of the distance between two blocks.
fn distance_squared(a: BlockPos, b: BlockPos) -> i64 {
    [(a.x, b.x), (a.y, b.y), (a.z, b.z)]
        .into_iter()
        .map(|(a, b)| {
            let d = i64::from(a) - i64::from(b);
            d.saturating_mul(d)
        })
        .fold(0, i64::saturating_add)
}

impl PoiIndex {
    /// The points within `radius` blocks of `center` on both x and z, at any height
    /// (`getInSquare`), whose type ID `types` accepts.
    pub fn in_square<'a>(
        &'a self,
        types: impl Fn(&str) -> bool + 'a,
        center: BlockPos,
        radius: i32,
        occupancy: Occupancy,
    ) -> impl Iterator<Item = &'a PoiRecord> + 'a {
        let reach = radius.max(0).div_euclid(16) + 1;
        let (cx, cz) = (center.x.div_euclid(16), center.z.div_euclid(16));
        let (min_x, max_x) = (cx.saturating_sub(reach), cx.saturating_add(reach));
        let limit = i64::from(radius);
        let near = move |a: i32, b: i32| (i64::from(a) - i64::from(b)).abs() <= limit;
        (cz.saturating_sub(reach)..=cz.saturating_add(reach))
            .flat_map(move |z| self.chunks.range((z, min_x)..=(z, max_x)))
            .flat_map(|(_, chunk)| chunk.sections.values())
            .flat_map(|section| section.records.values())
            .filter(move |r| near(r.pos.x, center.x) && near(r.pos.z, center.z))
            .filter(move |r| occupancy.accepts(r) && types(&r.kind))
    }

    /// The points of [`Self::in_square`] that are also within `radius` in a straight
    /// line (`getInRange`).
    pub fn in_range<'a>(
        &'a self,
        types: impl Fn(&str) -> bool + 'a,
        center: BlockPos,
        radius: i32,
        occupancy: Occupancy,
    ) -> impl Iterator<Item = &'a PoiRecord> + 'a {
        let limit = i64::from(radius) * i64::from(radius);
        self.in_square(types, center, radius, occupancy)
            .filter(move |r| distance_squared(r.pos, center) <= limit)
    }

    /// The nearest point within `radius` that `keep` accepts (`findClosest`).
    /// Of equally near points the first in iteration order wins.
    #[must_use]
    pub fn nearest<'a>(
        &'a self,
        types: impl Fn(&str) -> bool + 'a,
        keep: impl Fn(BlockPos) -> bool,
        center: BlockPos,
        radius: i32,
        occupancy: Occupancy,
    ) -> Option<&'a PoiRecord> {
        self.in_range(types, center, radius, occupancy)
            .filter(|r| keep(r.pos))
            .min_by_key(|r| distance_squared(r.pos, center))
    }

    /// Claims a ticket of the first point within `radius` with space that `keep`
    /// accepts (`take`), and returns its position.
    pub fn take(
        &mut self,
        types: impl Fn(&str) -> bool,
        keep: impl Fn(&PoiRecord) -> bool,
        center: BlockPos,
        radius: i32,
    ) -> Option<BlockPos> {
        let pos = self
            .in_range(types, center, radius, Occupancy::HasSpace)
            .find(|r| keep(r))?
            .pos;
        self.claim(pos).then_some(pos)
    }
}
