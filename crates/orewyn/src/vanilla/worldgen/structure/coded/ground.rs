//! `ScatteredFeaturePiece`: moving a piece to the ground before it is placed.
//!
//! Vanilla keeps the height on the piece, as the first chunk that asks finds it. orewyn keeps it in
//! the chunks that the piece meets ([`crate::vanilla::worldgen::features::Region::note`]), so that it
//! depends on the order of decoration as vanilla's does and on nothing else.

use super::{Ctx, Frame, Site};
use crate::vanilla::worldgen::features::{ChunkData, Heightmap};

impl Frame {
    /// Where the height of this piece is kept: the corner it was made at.
    fn key(&self) -> [i32; 3] {
        let b = self.bbox();
        [b.min[0], self.floor, b.min[2]]
    }

    /// `heightPosition`: the ground height that the piece settled on, if it has.
    #[must_use]
    pub fn height(&self) -> Option<i32> {
        self.height.get()
    }

    /// Puts the box where `chunk` says it settled, or where it was made.
    pub fn restore(&self, chunk: Option<&ChunkData>) {
        self.apply(chunk.and_then(|c| c.note(self.key())));
    }

    fn apply(&self, kept: Option<[i32; 2]>) {
        let y = kept.map_or(self.floor, |[_, y]| y);
        self.move_by([0, y - self.bbox().min[1], 0]);
        self.height.set(kept.map(|[height, _]| height));
    }

    /// Moves the box to where it settled, or settles it on the ground height that `find` gives,
    /// `offset` below the floor; `false` without one.
    fn settle(
        &self,
        ctx: &mut Ctx<'_>,
        offset: i32,
        find: impl FnOnce(&mut Ctx<'_>) -> Option<i32>,
    ) -> bool {
        let key = self.key();
        let mut kept = ctx.region.note(key);
        if kept.is_none() {
            kept = find(ctx).map(|height| [height, height + offset]);
            if let Some(value) = kept {
                let b = self.bbox();
                let chunks = (
                    (b.min[0] >> 4, b.min[2] >> 4),
                    (b.max[0] >> 4, b.max[2] >> 4),
                );
                ctx.region.keep_note(key, value, chunks);
            }
        }
        self.apply(kept);
        kept.is_some()
    }

    /// `updateAverageGroundHeight`: moves the box so that its floor is `offset` above the
    /// average ground of the columns inside the chunk; `false` when it has none there.
    pub fn settle_on_average(&self, ctx: &mut Ctx<'_>, site: &Site, offset: i32) -> bool {
        let b = self.bbox();
        self.settle(ctx, offset, |ctx| {
            let (mut total, mut count) = (0, 0);
            for z in b.min[2]..=b.max[2] {
                for x in b.min[0]..=b.max[0] {
                    if site.chunk_box.contains([x, 64, z]) {
                        total += ctx.region.height(Heightmap::MotionBlockingNoLeaves, x, z);
                        count += 1;
                    }
                }
            }
            (count > 0).then(|| total / count)
        })
    }

    /// `updateHeightPositionToLowestGroundHeight`: moves the box so that its floor is
    /// `offset` above the lowest ground under it.
    pub fn settle_on_lowest(&self, ctx: &mut Ctx<'_>, offset: i32) {
        let b = self.bbox();
        self.settle(ctx, offset, |ctx| {
            let mut lowest = ctx.region.max_y() + 1;
            for z in b.min[2]..=b.max[2] {
                for x in b.min[0]..=b.max[0] {
                    lowest = lowest.min(ctx.region.height(Heightmap::MotionBlockingNoLeaves, x, z));
                }
            }
            Some(lowest)
        });
    }
}
