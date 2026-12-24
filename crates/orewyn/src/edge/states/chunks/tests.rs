use super::ChunkOut;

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
