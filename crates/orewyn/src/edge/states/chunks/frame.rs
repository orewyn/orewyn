//! The framed packet of a chunk, which every client that gets the chunk shares.

use std::sync::Arc;

use orewyn_shared::world::Chunk;

use crate::edge::chunk_wire::chunk_payload;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;

/// The framed packet of a chunk, shared with every client that the chunk goes to.
pub(super) fn chunk_frame(ctx: &EdgeContext, chunk: &Arc<Chunk>) -> Result<Arc<[u8]>, EdgeError> {
    ctx.frames
        .frame(chunk, || {
            let payload =
                chunk_payload(chunk, ctx.settings.blocks.as_deref()).map_err(|e| e.to_string())?;
            let threshold = ctx
                .settings
                .compression
                .map(|t| usize::try_from(t).unwrap_or(usize::MAX));
            Ok(crate::net::frame::encode(&payload, threshold))
        })
        .map_err(EdgeError::Setup)
}
