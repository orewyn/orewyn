//! A client that gets off a horse is put to its side, as vanilla puts it.

use orewyn::tools::testclient::Seen;

use super::{START, saddle_and_mount, summon, world};
use crate::common::worlds::next_seen;

#[tokio::test]
async fn a_client_that_gets_off_a_horse_is_put_to_its_side() {
    let (instance, mut ann) = world().await;
    let horse = summon(&instance, &mut ann, "horse").await;
    saddle_and_mount(&mut ann, horse, "saddle").await;
    ann.sneak(true).await.unwrap();
    let (x, y, z) = loop {
        if let Seen::Teleport { position, .. } = next_seen(&mut ann).await {
            break position;
        }
    };
    // Half the widths of the horse and of the player, along the longer side.
    let out = (x - START.0).abs().max((z - START.2).abs());
    assert!((out - 0.998).abs() < 0.01, "{x} {y} {z}");
    assert!((y - START.1).abs() < 0.01, "{x} {y} {z}");
    instance.shutdown().await;
}
