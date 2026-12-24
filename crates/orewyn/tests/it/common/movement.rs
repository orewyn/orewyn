//! Walking a test client and reading the setbacks it gets.

use std::time::Duration;

use orewyn::tools::testclient::{Seen, TestClient};

use super::worlds::seen;

pub const PATIENCE: Duration = Duration::from_mins(1);

pub async fn walk(client: &mut TestClient, path: &[[f64; 3]]) -> Vec<Seen> {
    for &[x, y, z] in path {
        client.move_to(x, y, z).await.unwrap();
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
    seen(client, 500).await
}

/// Walks, then waits for what the walk must cause: a busy machine answers
/// later than any fixed window.
pub async fn walk_until(
    client: &mut TestClient,
    path: &[[f64; 3]],
    wanted: impl Fn(&Seen) -> bool,
) -> Vec<Seen> {
    let mut got = walk(client, path).await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while !got.iter().any(&wanted) && tokio::time::Instant::now() < deadline {
        got.extend(seen(client, 200).await);
    }
    got
}

pub fn teleport(s: &Seen) -> bool {
    matches!(s, Seen::Teleport { .. })
}

/// The setbacks among what a client saw, confirmed.
pub async fn setbacks(client: &mut TestClient, seen: &[Seen]) -> Vec<(f64, f64, f64)> {
    let mut at = Vec::new();
    for s in seen {
        if let Seen::Teleport { id, position, .. } = *s {
            client.confirm_teleport(id, position).await.unwrap();
            at.push(position);
        }
    }
    at
}
