//! Waits until a spectator is shown an entity.

use orewyn::tools::testclient::{Other, TestClient};
use uuid::Uuid;

use crate::common::worlds::others_until;

/// The entity ID that the client is shown the UUID with, once it is.
pub async fn shown(client: &mut TestClient, uuid: Uuid) -> i32 {
    let id = |of: &[Other]| {
        of.iter().find_map(|o| match o {
            Other::Spawned { id, uuid: u, .. } if *u == uuid => Some(*id),
            _ => None,
        })
    };
    let got = others_until(client, |got| id(got).is_some()).await;
    id(&got).unwrap_or_else(|| panic!("{uuid} was not shown: {got:?}"))
}

/// Waits until the client sees an entity at `x`.
pub async fn reaches(client: &mut TestClient, x: f64) {
    let there = |o: &Other| {
        matches!(o, Other::Moved { position, .. } | Other::Spawned { position, .. }
            if (position.0 - x).abs() < 0.01)
    };
    let got = others_until(client, |got| got.iter().any(there)).await;
    assert!(got.iter().any(there), "{got:?}");
}
