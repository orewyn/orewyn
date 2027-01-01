//! The framed packet of a chunk, which every client that gets the chunk shares.

use std::sync::Arc;

use orewyn_shared::world::Chunk;

use crate::edge::chunk_wire::chunk_payload;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;

/// The framed packets of `chunks`, with a yield after each one that is built here: a build
/// takes long enough that a batch of them would hold the other connections of the thread.
pub(super) async fn chunk_frames<'a>(
    ctx: &EdgeContext,
    chunks: impl Iterator<Item = &'a Arc<Chunk>>,
) -> Result<Vec<Arc<[u8]>>, EdgeError> {
    let mut frames = Vec::new();
    for chunk in chunks {
        let (frame, built) = chunk_frame(ctx, chunk)?;
        frames.push(frame);
        if built {
            tokio::task::yield_now().await;
        }
    }
    Ok(frames)
}

/// The framed packet of a chunk, shared with every client that the chunk goes to, and whether
/// this call built it.
fn chunk_frame(ctx: &EdgeContext, chunk: &Arc<Chunk>) -> Result<(Arc<[u8]>, bool), EdgeError> {
    let mut built = false;
    let frame = ctx
        .frames
        .frame(chunk, || {
            built = true;
            let payload =
                chunk_payload(chunk, ctx.settings.blocks.as_deref()).map_err(|e| e.to_string())?;
            let threshold = ctx
                .settings
                .compression
                .map(|t| usize::try_from(t).unwrap_or(usize::MAX));
            Ok(crate::net::frame::encode(&payload, threshold))
        })
        .map_err(EdgeError::Setup)?;
    Ok((frame, built))
}
