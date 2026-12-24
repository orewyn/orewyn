//! Where a dead player comes back.

use orewyn_shared::world::Dimension;

use crate::kernel::tick::State;

impl State {
    /// The world that a player who died in `world` respawns in: the one that a Nether or an
    /// End leads back to, as vanilla returns to the Overworld, and otherwise the same one.
    ///
    /// `ponytail:` without a bed or an anchor the spawn point is the world's, with no spread
    /// by `respawn_radius` (as at a join). Upgrade path: the spawn search of issue 207.
    pub(crate) fn respawn_world(&self, world: &str) -> String {
        let back = self.chunks.get(world).and_then(|chunks| {
            let links = chunks.links();
            match chunks.dimension() {
                d if d == Dimension::NETHER => links.nether.clone(),
                d if d == Dimension::END => links.end.clone(),
                _ => None,
            }
        });
        back.filter(|to| self.chunks.contains_key(to))
            .unwrap_or_else(|| world.to_owned())
    }
}
