//! Generate brings the mobs of the pieces.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::protocol::VarInt;
use orewyn::tools::testclient::protocol::generated::play::serverbound::JigsawGenerate;

use super::{placed, position, set};
use crate::common::building::registry_id;

#[tokio::test]
async fn generate_brings_the_mobs_of_the_piece() {
    let (instance, mut ann) = placed("jigsaw-mobs").await;
    set(
        &mut ann,
        "minecraft:village/plains/villagers",
        "minecraft:bottom",
    )
    .await;
    let press = JigsawGenerate {
        pos: position(),
        levels: VarInt(0),
        keep_jigsaws: false,
    };
    ann.send_packet(&press).await.unwrap();
    let others = ann.others_for(Duration::from_secs(2)).await.unwrap();
    let villager = registry_id("entity_type", "villager");
    let villagers = others
        .iter()
        .filter(|o| matches!(o, Other::Spawned { kind, .. } if *kind == villager));
    assert_eq!(villagers.count(), 1);
    instance.shutdown().await;
}
