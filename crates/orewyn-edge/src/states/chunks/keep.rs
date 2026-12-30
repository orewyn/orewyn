//! The chunks of a client that a move leaves in play.

use super::ChunkOut;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::protocol::marker;

impl ChunkOut {
    /// Takes over what the client holds.
    pub(crate) fn take_over(&mut self, from: &mut Self) {
        self.held = std::mem::take(&mut from.held);
    }

    /// Makes the client forget every chunk that it holds.
    pub(crate) async fn forget_all(&mut self, io: &mut Io<marker::Play>) -> Result<(), EdgeError> {
        let held: Vec<_> = self.held.iter().copied().collect();
        self.forget(io, &held).await
    }
}
