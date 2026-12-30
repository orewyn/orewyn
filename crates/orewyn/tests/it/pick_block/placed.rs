//! A picked block keeps its data when its item is placed and picked again.

use crate::common;

use common::building::{item, joined, passes};
use common::inventory::Player;
use orewyn::instance::Instance;
use orewyn::tools::testclient::Screen;

use super::{AT, hotbar, pick, pick_at, set_block, start};

/// The components of the one item that has some, wherever it is.
fn data_of(screen: &Screen) -> String {
    let found: Vec<&String> = screen.components.iter().map(|(_, c)| c).collect();
    format!("{found:?}")
}

/// Sets `block`, picks it with its data, places the item beside it and picks that one too:
/// the components of both picks.
async fn pick_place_pick(
    instance: &Instance,
    player: &mut Player,
    block: &str,
) -> (String, String) {
    const BESIDE: [i32; 3] = [AT[0], AT[1], AT[2] + 1];
    set_block(instance, &mut player.client, block).await;
    let (held, screen) = pick(&mut player.client, true).await;
    let slot = hotbar(usize::try_from(held.unwrap()).unwrap());
    let picked = data_of(&screen.unwrap());
    player.use_on([BESIDE[0], BESIDE[1] - 1, BESIDE[2]]).await;
    // Without the item, the second pick has to add what the placed block gives.
    let slot = i16::try_from(slot).unwrap();
    player
        .client
        .set_creative_slot(slot, item("dirt"))
        .await
        .unwrap();
    let (_, screen) = pick_at(&mut player.client, BESIDE, true, true).await;
    let placed = data_of(&screen.expect("the placed block's item"));
    set_block(instance, &mut player.client, "air").await;
    instance.command(&format!(
        "setblock {} {} {} air",
        BESIDE[0], BESIDE[1], BESIDE[2]
    ));
    passes(&mut player.client, BESIDE, "air").await;
    (picked, placed)
}

#[tokio::test]
async fn a_picked_block_keeps_its_data_when_placed() {
    let instance = start("creative").await;
    let mut player = Player::new(joined(&instance, "Ann").await);
    for (block, kept) in [
        (
            r#"furnace{Items:[{Slot:0b,id:"minecraft:raw_iron",count:3}],cooking_total_time:123s}"#,
            "cooking_total_time",
        ),
        (
            r#"player_head{custom_name:"Head",note_block_sound:"minecraft:ambient.cave"}"#,
            "ambient.cave",
        ),
        ("beehive[honey_level=3]", "honey_level"),
    ] {
        let (picked, placed) = pick_place_pick(&instance, &mut player, block).await;
        assert!(picked.contains(kept), "{picked}");
        assert_eq!(placed, picked, "{block}");
    }

    // Only an operator gives a sign its data.
    let sign = "oak_sign{is_waxed:1b}";
    let (picked, placed) = pick_place_pick(&instance, &mut player, sign).await;
    assert!(picked.contains("is_waxed"), "{picked}");
    // A placed sign has the data of a blank one.
    assert!(!placed.contains(r#"("is_waxed", Byte(1))"#), "{placed}");
    instance.shutdown().await;
}
