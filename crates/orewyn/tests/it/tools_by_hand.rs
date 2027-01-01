//! An axe, a hoe and a shovel in the hand: what a client sees and hears.

use crate::common;

use common::building::{
    HOTBAR, assert_blocks, item, joined, passes, seen_until_ack, start_still, state_of,
};
use common::inventory::Player;
use common::worlds::seen_until;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Dropped, Seen, TestClient};

/// The block beside the player, on the floor.
const AT: [i32; 3] = [2, 63, 0];
async fn creative() -> (Instance, TestClient) {
    let instance = start_still("creative").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

async fn set(instance: &Instance, ann: &mut TestClient, block: &str) {
    instance.command(&format!("setblock 2 63 0 {block}"));
    passes(ann, AT, block.trim_end_matches(" strict")).await;
}

/// Uses `name` on the block and returns what the client sees and hears of it, once the
/// instance has answered the click.
async fn use_on(ann: &mut TestClient, name: &str) -> Vec<Seen> {
    ann.set_creative_slot(HOTBAR, item(name)).await.unwrap();
    ann.use_item_on(AT, BlockFace::Up, 1).await.unwrap();
    seen_until_ack(ann, 1).await
}

#[tokio::test]
async fn honeycomb_and_an_axe_leave_copper_as_it_is() {
    let (instance, mut ann) = creative().await;
    set(&instance, &mut ann, "exposed_copper").await;
    use_on(&mut ann, "honeycomb").await;
    assert_blocks(&ann, &[(AT, state_of("exposed_copper"))]);
    use_on(&mut ann, "iron_axe").await;
    assert_blocks(&ann, &[(AT, state_of("exposed_copper"))]);
    set(&instance, &mut ann, "waxed_copper_block").await;
    use_on(&mut ann, "iron_axe").await;
    assert_blocks(&ann, &[(AT, state_of("waxed_copper_block"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_shield_in_the_other_hand_holds_the_axe_back() {
    let (instance, mut ann) = creative().await;
    set(&instance, &mut ann, "oak_log").await;
    ann.set_creative_slot(45, item("shield")).await.unwrap();
    use_on(&mut ann, "iron_axe").await;
    assert_blocks(&ann, &[(AT, state_of("oak_log"))]);
    ann.sneak(true).await.unwrap();
    use_on(&mut ann, "iron_axe").await;
    assert_blocks(&ann, &[(AT, state_of("stripped_oak_log"))]);
    instance.shutdown().await;
}

/// Uses `tool` on `before` and asserts the block that is left, and that another player hears it.
async fn turns(tool: &str, before: &str, after: &str) {
    let (instance, mut ann) = creative().await;
    let mut bob = joined(&instance, "Bob").await;
    set(&instance, &mut ann, before).await;
    passes(&mut bob, AT, before).await;
    use_on(&mut ann, tool).await;
    assert_blocks(&ann, &[(AT, state_of(after))]);
    let heard = |s: &Seen| matches!(s, Seen::Sound(..));
    seen_until(&mut bob, |_, got| got.iter().any(heard)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_axe_strips_wood_and_keeps_its_axis() {
    turns("iron_axe", "oak_log[axis=x]", "stripped_oak_log[axis=x]").await;
    turns("stone_axe", "crimson_hyphae", "stripped_crimson_hyphae").await;
}

#[tokio::test]
async fn a_hoe_tills_dirt_and_a_shovel_makes_a_path() {
    turns("iron_hoe", "grass_block", "farmland").await;
    turns("iron_hoe", "coarse_dirt", "dirt").await;
    turns("iron_shovel", "podzol", "dirt_path").await;
}

#[tokio::test]
async fn a_hoe_and_a_shovel_need_air_above_and_not_a_click_from_below() {
    let (instance, mut ann) = creative().await;
    for (tool, face) in [
        ("iron_hoe", BlockFace::Down),
        ("iron_shovel", BlockFace::Down),
    ] {
        set(&instance, &mut ann, "dirt").await;
        ann.set_creative_slot(HOTBAR, item(tool)).await.unwrap();
        ann.use_item_on(AT, face, 1).await.unwrap();
        seen_until_ack(&mut ann, 1).await;
        assert_blocks(&ann, &[(AT, state_of("dirt"))]);
    }
    instance.command("setblock 2 64 0 stone");
    passes(&mut ann, [2, 64, 0], "stone").await;
    for tool in ["iron_hoe", "iron_shovel"] {
        use_on(&mut ann, tool).await;
        assert_blocks(&ann, &[(AT, state_of("dirt"))]);
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hoe_takes_the_roots_out_of_rooted_dirt() {
    let (instance, mut ann) = creative().await;
    set(&instance, &mut ann, "rooted_dirt").await;
    let got = use_on(&mut ann, "iron_hoe").await;
    assert_blocks(&ann, &[(AT, state_of("dirt"))]);
    let roots = item("hanging_roots");
    let dropped = |s: &Seen| matches!(s, Seen::Dropped(Dropped::Item(_, i)) if i.item == roots);
    if !got.iter().any(dropped) {
        seen_until(&mut ann, |_, more| more.iter().any(dropped)).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_tool_wears_in_survival() {
    let instance = start_still("survival").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("give Ann iron_hoe");
    instance.command("setblock 2 63 0 dirt");
    let [x, y, z] = AT;
    let dirt = state_of("dirt");
    ann.until(|p| p.own.at(36).is_some() && p.client.block_at(x, y, z) == dirt)
        .await;
    ann.client.select_slot(0).await.unwrap();
    ann.use_on(AT).await;
    assert_blocks(&ann.client, &[(AT, state_of("farmland"))]);
    ann.until(|p| p.own.slots.iter().any(|s| s.1.damage > 0))
        .await;
    let hoe = ann.own.slots.iter().find(|s| s.1.item == item("iron_hoe"));
    assert_eq!(hoe.map(|s| s.1.damage), Some(1), "{:?}", ann.own);
    instance.shutdown().await;
}
