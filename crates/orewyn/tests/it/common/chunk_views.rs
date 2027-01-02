//! Waiting for the chunks that a view distance gives a client.

use std::time::Duration;

use orewyn::tools::testclient::TestClient;

use super::clock::{self, InGame};

/// Reads until the client holds the square of chunks of `view`.
pub async fn holds(client: &mut TestClient, view: usize) {
    let wanted = (2 * view + 1).pow(2);
    let deadline = clock::now() + Duration::from_secs(30);
    while client.chunk_positions().len() != wanted {
        assert!(
            clock::now() < deadline,
            "{} chunks, not {wanted}",
            client.chunk_positions().len()
        );
        client.seen_in(Duration::from_millis(100)).await.unwrap();
    }
}
