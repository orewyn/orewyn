use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use orewyn_shared::world::Chunk;

use super::ChunkOut;
use super::frame::chunk_frames;
use super::queue::tests::chunk;
use crate::edge::context::EdgeContext;
use crate::edge::states::play::tests::context;

/// How often the frames of `chunks` give the thread up before they are all there.
fn yields(ctx: &EdgeContext, chunks: &[Arc<Chunk>]) -> usize {
    let mut frames = pin!(chunk_frames(ctx, chunks.iter()));
    let mut cx = Context::from_waker(Waker::noop());
    let mut yields = 0;
    loop {
        match frames.as_mut().poll(&mut cx) {
            Poll::Pending => yields += 1,
            Poll::Ready(built) => {
                assert_eq!(built.map(|f| f.len()).ok(), Some(chunks.len()));
                return yields;
            }
        }
    }
}

#[test]
fn a_batch_gives_the_thread_up_after_each_frame_that_it_builds() {
    let ctx = context();
    let chunks = [chunk(0), chunk(1), chunk(2)];
    assert_eq!(yields(&ctx, &chunks), 3);
    // Frames that another client's batch built cost nothing to take.
    assert_eq!(yields(&ctx, &chunks), 0);
}

/// A chunk packet leaves out the open sky, so a client must drop a chunk before it gets the
/// chunk a second time: only then is the light that it holds for those layers gone.
#[test]
fn a_chunk_that_is_sent_again_is_one_that_the_client_holds() {
    let mut out = ChunkOut::default();
    assert!(!out.holds(3, -2));
    assert!(out.holds(3, -2));
    assert!(!out.holds(4, -2));

    // A world change empties the client.
    out.clear();
    assert!(!out.holds(3, -2));
}
