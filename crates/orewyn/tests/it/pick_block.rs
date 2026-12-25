//! The pick key on a block: what it selects, fetches and adds, in creative and in survival.

use crate::common;

use common::building::{HOTBAR, item, joined, plain, providers, world};
use common::inventory::Player;
use common::worlds::seen;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;
use orewyn::tools::testclient::{Screen, Seen, TestClient};

/// Blocks within reach of a player at the spawn.
const AT: [i32; 3] = [2, 63, 0];

async fn start(mode: &str) -> Instance {
    let config = plain(&world(mode, 0.5, None));
    Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts")
}

async fn set_block(instance: &Instance, client: &mut TestClient, block: &str) {
    let [x, y, z] = AT;
    instance.command(&format!("setblock {x} {y} {z} {block}"));
    seen(client, 300).await;
}

/// Presses the pick key and returns the held slot the client is told, and the last inventory.
async fn pick(client: &mut TestClient, data: bool) -> (Option<i32>, Option<Screen>) {
    client.pick_block(AT, data).await.unwrap();
    let got = seen(client, 500).await;
    let held = got.iter().rev().find_map(|s| match s {
        Seen::HeldSlot(slot) => Some(*slot),
        _ => None,
    });
    let screen = got.into_iter().rev().find_map(|s| match s {
        Seen::Screen(screen) if screen.window == 0 => Some(screen),
        _ => None,
    });
    (held, screen)
}

fn held_item(screen: &Screen, slot: usize) -> Option<i32> {
    screen.at(slot).map(|s| s.item)
}

fn hotbar(slot: usize) -> usize {
    usize::try_from(HOTBAR).unwrap() + slot
}

#[tokio::test]
async fn creative_adds_the_item_that_vanilla_gives() {
    let instance = start("creative").await;
    let mut ann = joined(&instance, "Ann").await;

    set_block(&instance, &mut ann, "wheat").await;
    let (held, screen) = pick(&mut ann, false).await;
    assert_eq!(held, Some(0));
    assert_eq!(
        held_item(&screen.unwrap(), hotbar(0)),
        Some(item("wheat_seeds"))
    );

    // The next item goes into the next empty slot; a wall torch gives a torch.
    set_block(&instance, &mut ann, "wall_torch").await;
    let (held, screen) = pick(&mut ann, false).await;
    assert_eq!(held, Some(1));
    assert_eq!(held_item(&screen.unwrap(), hotbar(1)), Some(item("torch")));

    // One that the hotbar has is only selected.
    set_block(&instance, &mut ann, "wheat").await;
    let (held, screen) = pick(&mut ann, false).await;
    assert_eq!((held, screen), (Some(0), None));

    // Air gives nothing.
    set_block(&instance, &mut ann, "air").await;
    let (held, screen) = pick(&mut ann, false).await;
    assert_eq!((held, screen), (None, None));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_full_hotbar_moves_the_replaced_stack_away() {
    let instance = start("creative").await;
    let mut ann = joined(&instance, "Ann").await;
    for slot in 0..9 {
        ann.set_creative_slot(HOTBAR + slot, item("dirt"))
            .await
            .unwrap();
    }
    set_block(&instance, &mut ann, "stone").await;
    let (held, screen) = pick(&mut ann, false).await;
    let screen = screen.unwrap();
    assert_eq!(held, Some(0));
    assert_eq!(held_item(&screen, hotbar(0)), Some(item("stone")));
    assert_eq!(held_item(&screen, 9), Some(item("dirt")));
    instance.shutdown().await;
}

#[tokio::test]
async fn survival_fetches_what_the_player_has_and_adds_nothing() {
    let instance = start("creative").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.set_creative_slot(HOTBAR, item("dirt")).await.unwrap();
    ann.set_creative_slot(12, item("stone")).await.unwrap();
    // The console command must not overtake the slots.
    seen(&mut ann, 300).await;
    instance.command("gamemode survival Ann");
    seen(&mut ann, 300).await;

    set_block(&instance, &mut ann, "stone").await;
    let (held, screen) = pick(&mut ann, true).await;
    let screen = screen.unwrap();
    // It comes to the first empty slot of the hotbar.
    assert_eq!(held, Some(1));
    assert_eq!(held_item(&screen, hotbar(1)), Some(item("stone")));
    assert_eq!(held_item(&screen, 12), None);

    set_block(&instance, &mut ann, "oak_planks").await;
    let (held, screen) = pick(&mut ann, true).await;
    assert_eq!((held, screen), (Some(1), None));
    instance.shutdown().await;
}

#[tokio::test]
async fn block_data_comes_when_a_creative_client_asks() {
    let instance = start("creative").await;
    let mut ann = joined(&instance, "Ann").await;

    // A furnace with something in it has a block entity.
    set_block(&instance, &mut ann, "furnace").await;
    let mut player = Player::new(ann);
    player
        .client
        .set_creative_slot(HOTBAR, item("raw_iron"))
        .await
        .unwrap();
    player.use_on(AT).await;
    let window = player.window();
    player.click(window, 30, 0, ContainerInput::QuickMove).await;
    player.wait(300).await;
    player.close().await;
    let mut ann = player.client;

    let (_, screen) = pick(&mut ann, false).await;
    assert_eq!(screen.unwrap().components, []);
    let (_, screen) = pick(&mut ann, true).await;
    let components = screen.unwrap().components;
    let furnace = &components.first().unwrap().1;
    assert!(furnace.contains("BlockEntityData"), "{furnace}");
    assert!(furnace.contains("Container"), "{furnace}");

    // An empty hive is the plain item: picking it again only selects it.
    set_block(&instance, &mut ann, "beehive").await;
    pick(&mut ann, false).await;
    let (_, screen) = pick(&mut ann, false).await;
    assert_eq!(screen, None);
    set_block(&instance, &mut ann, "piston_head[type=sticky]").await;
    let (held, screen) = pick(&mut ann, false).await;
    let slot = hotbar(usize::try_from(held.unwrap()).unwrap());
    assert_eq!(
        held_item(&screen.unwrap(), slot),
        Some(item("sticky_piston"))
    );

    // A hive keeps its honey level with and without the block entity's data.
    set_block(&instance, &mut ann, "beehive[honey_level=3]").await;
    let (_, screen) = pick(&mut ann, false).await;
    let components = screen.unwrap().components;
    let hive = &components.last().unwrap().1;
    assert!(hive.contains("honey_level") && hive.contains('3'), "{hive}");
    instance.shutdown().await;
}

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
    seen(&mut player.client, 300).await;
    player.client.pick_block(BESIDE, true).await.unwrap();
    let got = seen(&mut player.client, 500).await;
    let screen = got.into_iter().rev().find_map(|s| match s {
        Seen::Screen(screen) if screen.window == 0 => Some(screen),
        _ => None,
    });
    let placed = data_of(&screen.expect("the placed block's item"));
    set_block(instance, &mut player.client, "air").await;
    instance.command(&format!(
        "setblock {} {} {} air",
        BESIDE[0], BESIDE[1], BESIDE[2]
    ));
    seen(&mut player.client, 300).await;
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
