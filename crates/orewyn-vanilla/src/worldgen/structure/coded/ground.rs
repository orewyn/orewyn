//! `ScatteredFeaturePiece`: moving a piece to the ground before it is placed.

use super::{Ctx, Frame, Site};
use crate::worldgen::features::Heightmap;

impl Frame {
    /// `updateAverageGroundHeight`: moves the box so that its floor is `offset` above the
    /// average ground of the columns inside the chunk; `None` when it has none there.
    ///
    /// The caller keeps the result and calls once. Vanilla averages over the chunk that
    /// asks first, so see the order rule of [`super::super::piece::StructurePiece`].
    pub fn settle_on_average(&self, ctx: &mut Ctx<'_>, site: &Site, offset: i32) -> Option<i32> {
        let b = self.bbox();
        let (mut total, mut count) = (0, 0);
        for z in b.min[2]..=b.max[2] {
            for x in b.min[0]..=b.max[0] {
                if site.chunk_box.contains([x, 64, z]) {
                    total += ctx.region.height(Heightmap::MotionBlockingNoLeaves, x, z);
                    count += 1;
                }
            }
        }
        (count > 0).then(|| {
            let height = total / count;
            self.move_by([0, height - b.min[1] + offset, 0]);
            height
        })
    }

    /// `updateHeightPositionToLowestGroundHeight`: moves the box so that its floor is
    /// `offset` above the lowest ground under it.
    pub fn settle_on_lowest(&self, ctx: &mut Ctx<'_>, offset: i32) -> i32 {
        let b = self.bbox();
        let mut lowest = ctx.region.max_y() + 1;
        for z in b.min[2]..=b.max[2] {
            for x in b.min[0]..=b.max[0] {
                lowest = lowest.min(ctx.region.height(Heightmap::MotionBlockingNoLeaves, x, z));
            }
        }
        self.move_by([0, lowest - b.min[1] + offset, 0]);
        lowest
    }
}
