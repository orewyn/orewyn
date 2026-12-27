//! What the holders of points of interest are still owed, and what they lost: a ticket given
//! back in a chunk that is not loaded waits for it, and a claimed point whose block went is
//! told to the mobs.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::poi::PoiType;
use orewyn_shared::world::{ChunkPos, Status};

use super::world::WorldChunks;

impl WorldChunks {
    /// The type of the point at `pos` in a chunk at `full`.
    pub(crate) fn point_kind(&self, pos: Pos) -> Option<&'static PoiType> {
        let registry = self.registry()?;
        let at = ChunkPos::of_block(pos[0], pos[2]);
        let points = self.points_of(at, registry)?;
        points.iter().find(|p| p.pos == pos).map(|p| p.kind)
    }

    /// Gives one ticket of the point at `pos` back, now or once its chunk has loaded.
    ///
    /// `ponytail:` what still waits at a shutdown is lost. Upgrade path: save it with the
    /// tickets of the world.
    pub(crate) fn give_point_back(&mut self, pos: Pos) {
        let at = ChunkPos::of_block(pos[0], pos[2]);
        if self.is_full(at) {
            self.release_point(pos);
        } else if self.keeps_generated() {
            let owed = self.kept.owed.entry(at).or_default();
            owed.push(pos);
            if owed.len() == 1 {
                self.pin(at);
            }
        }
    }

    /// Gives back what waited for the chunks that are loaded now.
    pub(crate) fn pay_points_owed(&mut self) {
        let owed = self.kept.owed.keys().copied();
        let loaded: Vec<ChunkPos> = owed.filter(|&at| self.is_full(at)).collect();
        for at in loaded {
            for pos in self.kept.owed.remove(&at).into_iter().flatten() {
                self.release_point(pos);
            }
            self.unpin(at);
        }
    }

    /// The claimed points whose block went since the last call.
    pub(crate) fn take_lost_points(&mut self) -> Vec<Pos> {
        std::mem::take(&mut self.kept.lost)
    }

    fn is_full(&self, at: ChunkPos) -> bool {
        let entry = self.entries.get(&at);
        let chunk = entry.and_then(|e| e.chunk.as_ref());
        chunk.is_some_and(|c| c.status == Status::Full)
    }
}
