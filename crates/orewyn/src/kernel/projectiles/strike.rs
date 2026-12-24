//! What a projectile does to the block that it hits (`Projectile.onHitBlock`), and what a
//! block feels of an arrow that is in it (`Entity.checkInsideBlocks`).

use super::{Shot, Struck};
use crate::kernel::blocks::toucher::Toucher;
use crate::kernel::blocks::write::Editor;
use orewyn_shared::world::behaviour::BlockView as _;

impl Editor<'_> {
    /// Tells the block that a projectile hit it. Returns whether it was a target.
    pub(crate) fn struck(&mut self, hit: Struck, arrow: bool) -> bool {
        let Some(state) = self.chunks.state(hit.block) else {
            return false;
        };
        let mut target = false;
        self.live(state, |live, level| {
            target = live.projectile_hit(level, hit.block, hit.point, arrow);
        });
        target
    }
}

impl Shot {
    /// The box that blocks feel, of an arrow or a trident; other projectiles press nothing.
    ///
    /// `ponytail:` where it is at the end of the tick, not along its way. Upgrade path: with
    /// the other entities of `kernel::blocks::contacts`.
    pub(crate) fn toucher(&self) -> Option<Toucher> {
        self.flight
            .is_arrow()
            .then(|| Toucher::arrow(self.flight.body()))
    }
}
