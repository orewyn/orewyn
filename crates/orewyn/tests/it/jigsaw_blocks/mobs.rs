//! Generate brings the mobs of the pieces.

use orewyn::tools::testclient::protocol::VarInt;
use orewyn::tools::testclient::protocol::generated::play::serverbound::JigsawGenerate;

use super::{placed, position, set};
use crate::common::mobs::spawned;
use crate::common::worlds::others_until;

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
    let others = others_until(&mut ann, |got| spawned(got, "villager") > 0).await;
    assert_eq!(spawned(&others, "villager"), 1);
    instance.shutdown().await;
}
