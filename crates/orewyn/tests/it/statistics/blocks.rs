//! Blocks that a player uses, as the statistics screen counts them (issue #586).

use orewyn::tools::testclient::protocol::generated::types::{BlockFace, PlayerActionKind};

use super::Screen;
use crate::common::building::{dig, joined, start, world};
use crate::common::inventory::Player;

const NOTE: [i32; 3] = [2, 63, 0];
const BELL: [i32; 3] = [2, 63, 2];

#[tokio::test]
async fn using_note_blocks_and_bells_is_counted() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let blocks = [
        (NOTE, "note_block"),
        (BELL, "bell[attachment=floor,facing=east]"),
    ];
    for ([x, y, z], block) in blocks {
        instance.command(&format!("setblock {x} {y} {z} {block}"));
    }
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
    ann.wait(500).await;

    let screen = Screen::ask(&mut ann.client).await;
    for key in ["tune_noteblock", "play_noteblock", "bell_ring"] {
        assert_eq!(screen.custom(key), Some(1), "{key}");
    }
    instance.shutdown().await;
}
