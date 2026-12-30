//! What is heard of a player who glides (issue #3348).

use orewyn::tools::testclient::{Seen, TestClient};

use super::{heard, start};
use crate::common::building::item;
use crate::common::logs;
use crate::common::worlds::until;

/// The chest slot of the player's own window.
const CHEST: i16 = 6;

#[tokio::test]
async fn a_glide_is_heard_again_and_again_even_while_she_sneaks() {
    let (instance, mut ann, _dir) = start().await;
    ann.set_creative_slot(CHEST, item("elytra")).await.unwrap();
    ann.sneak(true).await.unwrap();
    ann.glide().await.unwrap();
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let glides = |got: &[Seen]| {
        let told = heard(got);
        told.iter()
            .filter(|h| h.starts_with("1 ElytraGlide 4 from 7 by player"))
            .count()
    };
    let got = until(&mut ann, read, |got| glides(got) >= 2).await;
    assert!(glides(&got) >= 2, "{:?} {:#?}", heard(&got), logs::lines());
    instance.shutdown().await;
}
