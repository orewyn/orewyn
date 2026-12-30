//! With every part off, the core still is a game: a player joins, moves, builds, fights, dies,
//! respawns, and uses a chest and the menu of a plugin.

use crate::common::clock::InGame;
use crate::common::clock::count_ticks;
use std::sync::Arc;
use std::time::Duration;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::protocol::generated::types::{ContainerInput, PlayerActionKind};
use orewyn::tools::testclient::{Fought, Seen, TestClient};

use super::{PARTS, off};
use crate::common;
use crate::loot_chests::{CHEST, WithChest};
use common::building::{assert_blocks, dig, item, state, with_mobs, world};
use common::clients::only;
use common::flat::Flat;
use common::inventory::Player;
use common::plugins;
use common::worlds::{join, seen, until};

/// The floor block that Ann digs, and where Ann builds with it.
const DUG: [i32; 3] = [1, 62, 0];
const BUILT: [i32; 3] = [0, 63, 1];

/// A dirt floor with one chest in it, the plugin `test:menu` and no part of survival.
async fn start() -> Instance {
    let dir = only("test:menu");
    let extra = with_mobs(&format!("{}{}", world("survival", 0.5, None), off(&PARTS)));
    let config = plugins::config(&dir, &extra);
    let flat = Flat {
        bedrock: state("bedrock").unwrap(),
        stone: state("dirt").unwrap(),
        glowstone: 0,
    };
    let generator = Arc::new(WithChest(Arc::new(flat)));
    let providers = WorldProviders::default().generator("test:flat", generator);
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

/// Joins and waits until the plugin has shown and closed its menu.
async fn arrive(instance: &Instance, name: &str) -> (TestClient, i32, Vec<Seen>) {
    let (mut client, joined) = join(instance, name).await;
    let mut got = Vec::new();
    for _ in 0..100 {
        got.extend(seen(&mut client, 100).await);
        if got.contains(&Seen::MenuClosed) {
            break;
        }
    }
    let chunks = client.wait_for_chunks(25, Duration::from_secs(30)).await;
    assert!(chunks.unwrap(), "no chunks");
    (client, joined.entity_id, got)
}

#[tokio::test]
async fn a_player_joins_moves_builds_fights_dies_and_uses_a_chest_and_a_menu() {
    let instance = start().await;
    let (mut ann, _, got) = arrive(&instance, "Ann").await;
    let menu = Seen::MenuOpened(2, "Shop".into());
    assert!(got.contains(&menu), "{got:?}");
    assert!(got.contains(&Seen::MenuClosed), "{got:?}");

    let mut ann = dig_and_keep(ann_at(&mut ann).await, ann).await;
    let dirt = item("dirt");
    assert_eq!(ann.own.total(dirt), 1, "{:?}", ann.own);
    store_in_chest(&mut ann).await;
    build(&mut ann).await;

    let mut ann = ann.client;
    let (bob, bob_id, _) = arrive(&instance, "Bob").await;
    fight(&mut ann, bob, bob_id).await;
    instance.shutdown().await;
}

async fn ann_at(ann: &mut TestClient) -> [i32; 3] {
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    DUG
}

/// Digs a block of dirt and walks over what falls.
async fn dig_and_keep(at: [i32; 3], client: TestClient) -> Player {
    let mut ann = Player::new(client);
    dig(&mut ann.client, PlayerActionKind::StartDestroyBlock, at, 1).await;
    ann.wait(1_200).await;
    dig(&mut ann.client, PlayerActionKind::StopDestroyBlock, at, 2).await;
    ann.wait(800).await;
    // Over the hole, down into it and out again.
    ann.client.move_to(1.5, 63.0, 0.5).await.unwrap();
    ann.client.move_to(1.5, 62.0, 0.5).await.unwrap();
    ann.until(|p| p.own.total(item("dirt")) > 0).await;
    ann.client.move_to(1.5, 63.0, 0.5).await.unwrap();
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    ann
}

/// Puts the dirt into the chest and takes it out again.
async fn store_in_chest(ann: &mut Player) {
    let dirt = item("dirt");
    // An empty hand opens the chest.
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(CHEST).await;
    assert_eq!(ann.screen().size, 63);
    // The first slot of the hotbar is 54: 27 of the chest and 27 above the hotbar.
    ann.click(ann.window(), 54, 0, ContainerInput::QuickMove)
        .await;
    ann.until(|p| p.screen().at(0).is_some()).await;
    assert_eq!(ann.screen().total(dirt), 1);
    ann.click(ann.window(), 0, 0, ContainerInput::QuickMove)
        .await;
    ann.until(|p| p.screen().at(0).is_none()).await;
    ann.close().await;
}

async fn build(ann: &mut Player) {
    let dirt = item("dirt");
    let held = ann.own.slots.iter().find(|(_, stack)| stack.item == dirt);
    let slot = held.map(|(at, _)| *at - 36).expect("dirt in the hotbar");
    ann.client
        .select_slot(i16::try_from(slot).unwrap())
        .await
        .unwrap();
    ann.use_on([BUILT[0], BUILT[1] - 1, BUILT[2]]).await;
    assert_blocks(&ann.client, &[(BUILT, state("dirt"))]);
}

/// Walks south of the spawn and then east, a block a step.
async fn walk(client: &mut TestClient, to: f64) {
    client.move_to(0.5, 63.0, -1.5).await.unwrap();
    let mut x = 0.5;
    while x < to {
        x += 1.0;
        client.move_to(x, 63.0, -1.5).await.unwrap();
        seen(client, 100).await;
    }
}

/// Ann walks to Bob, beats him to death with a fist, and Bob respawns.
async fn fight(ann: &mut TestClient, mut bob: TestClient, bob_id: i32) {
    walk(&mut bob, 7.5).await;
    // The blows land only if the instance followed Ann's walk: from the spawn Bob is out of
    // reach.
    walk(ann, 5.5).await;
    let mut got = Vec::new();
    for _ in 0..30 {
        ann.attack(bob_id).await.unwrap();
        got.extend(bob.fought_in(Duration::from_millis(650)).await.unwrap());
        if got.contains(&Fought::Health(0.0)) {
            break;
        }
    }
    assert!(got.contains(&Fought::Health(0.0)), "{got:?}");
    bob.respawn().await.unwrap();
    let back = |s: &Seen| matches!(s, Seen::Respawn { .. });
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(&mut bob, read, |got| got.iter().any(back)).await;
    assert!(got.iter().any(back), "{got:?}");
}
