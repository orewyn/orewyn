//! Blocks that a player uses, as the statistics screen counts them (issue #586).

use orewyn::tools::testclient::protocol::generated::types::{BlockFace, PlayerActionKind};

use super::Screen;
use crate::common::building::{dig, joined, start, world};
use crate::common::inventory::Player;

const NOTE: [i32; 3] = [2, 63, 0];
const BELL: [i32; 3] = [2, 63, 2];
const CAKE: [i32; 3] = [0, 63, 2];
const POT: [i32; 3] = [-2, 63, 0];
const CAULDRON: [i32; 3] = [-2, 63, 2];

#[tokio::test]
async fn using_note_blocks_bells_cakes_pots_and_cauldrons_is_counted() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let blocks = [
        (NOTE, "note_block"),
        (BELL, "bell[attachment=floor,facing=east]"),
        (CAKE, "cake"),
        (POT, "flower_pot"),
        (CAULDRON, "cauldron"),
    ];
    for ([x, y, z], block) in blocks {
        instance.command(&format!("setblock {x} {y} {z} {block}"));
    }
    // Cake is only eaten by the hungry.
    instance.command("effect give Ann hunger 2 255");
    ann.wait(2_500).await;

    ann.use_on(NOTE).await;
    dig(
        &mut ann.client,
        PlayerActionKind::StartDestroyBlock,
        NOTE,
        9,
    )
    .await;
    ann.use_side(BELL, BlockFace::West, 0.5).await;
    ann.use_on(CAKE).await;
    // Each goes into the slot that the one before left empty.
    for (item, at) in [("poppy", POT), ("water_bucket", CAULDRON)] {
        instance.command(&format!("give Ann {item}"));
        ann.wait(300).await;
        ann.client.select_slot(0).await.unwrap();
        ann.use_on(at).await;
    }
    ann.wait(500).await;

    let screen = Screen::ask(&mut ann.client).await;
    for key in [
        "tune_noteblock",
        "play_noteblock",
        "bell_ring",
        "eat_cake_slice",
        "pot_flower",
        "fill_cauldron",
    ] {
        assert_eq!(screen.custom(key), Some(1), "{key}");
    }
    instance.shutdown().await;
}
