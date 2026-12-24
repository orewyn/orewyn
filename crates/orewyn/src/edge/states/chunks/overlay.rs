//! Changes of the fake blocks, over the chunks that the client holds.

use orewyn_shared::world::{BlockRegistry, ChunkPos};

use super::ChunkOut;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::fakes;
use crate::model::FakeBlocks;
use crate::protocol::marker;

impl ChunkOut {
    /// Fake blocks changed: the client is told of those in the chunks it has; the others
    /// follow their chunk.
    pub(super) async fn fake(
        &mut self,
        io: &mut Io<marker::Play>,
        reg: Option<&BlockRegistry>,
        change: FakeBlocks,
    ) -> Result<(), EdgeError> {
        self.fakes.remove(&change.cleared);
        let (held, outbox) = (&self.held, &self.outbox);
        let has =
            |at: ChunkPos| held.contains(&(at.x, at.z)) && !outbox.iter().any(|c| c.pos == at);
        let now = self.fakes.insert(change.shown, has);
        fakes::show(io, reg, &now).await?;
        for restored in &change.restored {
            self.changed(io, restored, reg).await?;
        }
        Ok(())
    }
}
