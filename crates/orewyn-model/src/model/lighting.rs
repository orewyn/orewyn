//! The light of a world, between the kernel and `vanilla:lighting`
//! ([ADR-0480](../../../../docs/adr/ADR-0480-lighting-and-upgrade-traits-live-in-the-instance.md)).

use orewyn_shared::world::Chunk;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx};
use orewyn_shared::world::{ChunkLight, LightSection};

/// Lights chunks.
pub trait Lighting: Send + Sync {
    /// The light of `chunk`, with its neighbours at `features` or higher.
    ///
    /// # Errors
    ///
    /// Returns a message if the light cannot be calculated.
    fn light(
        &self,
        world: &WorldCtx,
        chunk: &Chunk,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<ChunkLight, String>;

    /// The light that differs after `changed`. `chunks` have the new blocks and the old light.
    fn update(&self, chunks: &[&Chunk], changed: &[Pos]) -> Vec<LightSection>;

    /// Whether a change from the state `old` to `new` can change light; yes if unsure.
    fn changes_light(&self, _old: u32, _new: u32) -> bool {
        true
    }

    /// Whether the change from `old` to `new` matters only to the sky light that falls straight
    /// down: no light changes where a block above the cell already takes from that light; no if
    /// unsure.
    fn only_dims_falling_light(&self, _old: u32, _new: u32) -> bool {
        false
    }

    /// The light levels that the state takes from what passes it, 0 to 15. A beacon's beam
    /// stops at 15.
    fn dampening(&self, _state: u32) -> u8 {
        0
    }
}
