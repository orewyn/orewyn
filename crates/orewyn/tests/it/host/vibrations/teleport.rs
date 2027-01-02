//! A plugin shows that a player teleported and makes its vibration.

use orewyn::tools::testclient::{Other, TestClient};

use super::{hearing, start};
use crate::common::building::joined;
use crate::common::logs;
use crate::common::worlds::others_until;

/// Vanilla's entity event of the portal particles of a teleport.
const TELEPORTED: i8 = 46;

/// The entity that `client` is told has teleported.
async fn teleported(client: &mut TestClient) -> Option<i32> {
    let find = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::Signalled(id, TELEPORTED) => Some(*id),
            _ => None,
        })
    };
    let got = others_until(client, |got| find(got).is_some()).await;
    find(&got)
}

#[tokio::test]
async fn a_plugin_shows_a_teleport_to_all_and_the_listeners_hear_it() {
    let (instance, mut ann, _dir) = start().await;
    let mut bob = joined(&instance, "Bob").await;
    ann.command("warped").await.unwrap();
    let own = teleported(&mut ann).await;
    assert!(own.is_some(), "{:#?}", logs::lines());
    assert_eq!(teleported(&mut bob).await, own);
    let wanted = ["1 Teleport 14 from 7 by player", "2 Teleport"];
    hearing(&mut ann, Vec::new(), &wanted).await;
    instance.shutdown().await;
}
