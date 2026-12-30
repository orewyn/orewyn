//! The pick key on a block: what it selects, fetches and adds, in creative and in survival.

mod placed;

use crate::common;
use crate::common::recipes;

use common::building::{HOTBAR, dig, item, joined, passes, seen_until_ack, world};
use common::inventory::{Player, some};
use common::worlds::{nothing_for, until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{ContainerInput, PlayerActionKind};
use orewyn::tools::testclient::{Screen, Seen, TestClient};

/// Blocks within reach of a player at the spawn.
const AT: [i32; 3] = [2, 63, 0];

async fn start(mode: &str) -> Instance {
    common::building::start(&world(mode, 0.5, None), "stone").await
}

async fn set_block(instance: &Instance, client: &mut TestClient, block: &str) {
    let [x, y, z] = AT;
    instance.command(&format!("setblock {x} {y} {z} {block}"));
    let state = block.split('{').next().unwrap_or(block);
    passes(client, AT, state).await;
}

/// What a pick can tell a client: the held slot and its inventory.
fn of_pick(s: &Seen) -> bool {
    matches!(s, Seen::HeldSlot(_)) || matches!(s, Seen::Screen(screen) if screen.window == 0)
}

/// The held slot that the client is told, and the last inventory that follows it.
fn told(got: &[Seen]) -> (Option<i32>, Option<Screen>) {
    let mut got = got.iter();
    let held = got.find_map(|s| match s {
        Seen::HeldSlot(slot) => Some(*slot),
        _ => None,
    });
    let screen = got.rev().find_map(|s| match s {
        Seen::Screen(screen) if screen.window == 0 => Some(screen.clone()),
        _ => None,
    });
    (held, screen)
}

/// Presses the pick key on the block at `at` and waits for the held slot, and with `changed`
/// for the inventory too. Without it no inventory may come.
async fn pick_at(
    client: &mut TestClient,
    at: [i32; 3],
    data: bool,
    changed: bool,
) -> (Option<i32>, Option<Screen>) {
    client.pick_block(at, data).await.unwrap();
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(client, read, |got| {
        let (held, screen) = told(got);
        held.is_some() && (screen.is_some() || !changed)
    })
    .await;
    if !changed {
        nothing_for(client, 500, of_pick).await;
    }
    told(&got)
}

/// A pick that changes the inventory.
async fn pick(client: &mut TestClient, data: bool) -> (Option<i32>, Option<Screen>) {
    pick_at(client, AT, data, true).await
}

/// A pick that only selects what the hotbar has.
async fn select(client: &mut TestClient, data: bool) -> (Option<i32>, Option<Screen>) {
    pick_at(client, AT, data, false).await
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
    let (held, screen) = select(&mut ann, false).await;
    assert_eq!((held, screen), (Some(0), None));

    // Air gives nothing.
    set_block(&instance, &mut ann, "air").await;
    ann.pick_block(AT, false).await.unwrap();
    nothing_for(&mut ann, 500, of_pick).await;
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
    // The console command must not overtake the slots: the acknowledgement follows them.
    dig(&mut ann, PlayerActionKind::AbortDestroyBlock, AT, 1).await;
    seen_until_ack(&mut ann, 1).await;
    instance.command("gamemode survival Ann");

    set_block(&instance, &mut ann, "stone").await;
    let (held, screen) = pick(&mut ann, true).await;
    let screen = screen.unwrap();
    // It comes to the first empty slot of the hotbar.
    assert_eq!(held, Some(1));
    assert_eq!(held_item(&screen, hotbar(1)), Some(item("stone")));
    assert_eq!(held_item(&screen, 12), None);

    set_block(&instance, &mut ann, "oak_planks").await;
    let (held, screen) = select(&mut ann, true).await;
    assert_eq!((held, screen), (Some(1), None));
    instance.shutdown().await;
}

#[tokio::test]
async fn block_data_comes_when_a_creative_client_asks() {
    let (_world, config) = recipes::given(&world("creative", 0.5, None));
    let instance = common::building::start(&config, "stone").await;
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
    player.until(|p| p.open.is_some()).await;
    let window = player.window();
    player.click(window, 30, 0, ContainerInput::QuickMove).await;
    player.until_shows(&[(0, some("raw_iron", 1))]).await;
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
    let (_, screen) = select(&mut ann, false).await;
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
