//! A plugin moves blocks over ticks: `test:pistons` pushes a chest, which a client sees slide
//! and arrive with its items
//! ([ADR-0785](../../../../../docs/adr/ADR-0785-plugins-move-blocks-over-ticks.md)).

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::building::{dig, joined, passes, registry_id, start_plugins, state_of, world};
use crate::common::clients::only_in;
use crate::common::inventory::{Player, some};
use crate::common::logs;
use crate::common::plugins::{Dir, packages_of, stage};
use crate::common::scene;
use crate::common::worlds::{nothing_for, seen, stays, until};
use crate::plugin_world_settings::read_until;
use crate::redstone::item_at;

/// A chest that holds three diamonds.
const CHEST: &str = "chest{Items:[{Slot:0b,id:\"minecraft:diamond\",count:3}]}";

fn manifest_of_pistons() -> String {
    "id = \"test:pistons\"\nversion = \"1.0.0\"\n\
        [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:display/write\", \"host:log/write\", \"host:worlds/read\"]\n\
        [blocks]\n\"minecraft:piston\" = [\"neighbour-change\", \"block-event\"]\n\
        \"minecraft:moving_piston\" = [\"moving-tick\"]\n"
        .to_owned()
}

async fn start() -> (Dir, Instance, Player) {
    logs::capture();
    let manifest = manifest_of_pistons();
    let dir = scene::add(stage(&[("orewyn_test_pistons", &[manifest])]));
    let instance = start_plugins(&dir, &world("creative", 0.5, None)).await;
    let ann = Player::new(joined(&instance, "Ann").await);
    (dir, instance, ann)
}

#[tokio::test]
async fn a_claimed_piston_slides_a_chest_that_keeps_its_items_and_pushes_an_item() {
    let (_dir, instance, mut ann) = start().await;
    scene::block(&instance, [2, 63, 0], "piston[facing=east]");
    scene::block(&instance, [3, 63, 0], CHEST);
    // Ann drops an item where the chest arrives and steps away.
    ann.client.move_to(4.5, 63.0, 0.5).await.unwrap();
    ann.client.look(0.0, 90.0).await.unwrap();
    scene::give(&instance, "Ann", "emerald", 1);
    ann.wait(500).await;
    dig(&mut ann.client, PlayerActionKind::DropItem, [0, 0, 0], 0).await;
    ann.client.move_to(4.5, 63.0, 2.5).await.unwrap();
    let mut item = None;
    let in_front = |x| (4.0..5.0).contains(&x);
    let before = item_at(&mut ann.client, &mut item, in_front).await;
    assert!(in_front(before), "the item lies at {before}");
    // Bob is 100 blocks away, too far to hear the piston.
    let mut bob = joined(&instance, "Bob").await;
    bob.move_to(100.5, 63.0, 0.5).await.unwrap();
    bob.seen_for(Duration::from_millis(500)).await.unwrap();
    scene::block(&instance, [1, 63, 0], "redstone_block");

    // The block event is what makes a client slide the blocks.
    let block = registry_id("block", "piston");
    let slid = Seen::BlockEvent((2, 63, 0), 0, 5, block);
    let extend = |s: &Seen| {
        matches!(s, Seen::PlayedSound { name, category, at, .. }
            if name == "minecraft:block.piston.extend" && category == "Block"
                && *at == (2.5, 63.5, 0.5))
    };
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let both = |got: &[Seen]| got.contains(&slid) && got.iter().any(extend);
    let got = until(&mut ann.client, read, both).await;
    assert!(both(&got), "{got:?} {:#?}", logs::lines());
    nothing_for(&mut bob, 500, extend).await;
    passes(&mut ann.client, [4, 63, 0], "chest").await;
    passes(&mut ann.client, [3, 63, 0], "air").await;
    passes(
        &mut ann.client,
        [2, 63, 0],
        "piston[facing=east,extended=true]",
    )
    .await;

    // The item that lay where the chest arrives was pushed out of its way. The client keeps
    // where each entity is, also for the packets that the reads above passed over.
    let pushed = |ann: &Player| ann.client.entities().any(|e| e.position.0 >= 5.0);
    for _ in 0..100 {
        if pushed(&ann) {
            break;
        }
        ann.wait(100).await;
    }
    let shown: Vec<_> = ann.client.entities().map(|e| e.position).collect();
    assert!(pushed(&ann), "the item was left: {shown:?}");

    ann.client.select_slot(8).await.unwrap();
    ann.use_on([4, 63, 0]).await;
    assert_eq!(ann.screen().at(0), some("diamond", 3));
    instance.shutdown().await;
}

/// The chest's items travel with the moving block, and stay on the server: a player who is
/// sent the chunk while the block moves is not told of them.
#[tokio::test]
async fn a_client_is_not_told_what_a_moving_block_carries() {
    logs::capture();
    let pistons = manifest_of_pistons();
    let ticks = "id = \"test:ticks\"\nversion = \"1.0.0\"\n[permissions]\nrequest = \
        [\"host:instance/read\", \"host:instance/manage\", \"host:worlds/read\", \"host:display/write\"]\n"
        .to_owned();
    let dir = scene::add(stage(&[
        ("orewyn_test_pistons", &[pistons]),
        ("orewyn_test_ticks", &[ticks]),
    ]));
    let instance = start_plugins(&dir, &world("creative", 0.5, None)).await;
    let mut ann = joined(&instance, "Ann").await;
    scene::block(&instance, [2, 63, 0], "piston[facing=east]");
    scene::block(&instance, [3, 63, 0], CHEST);
    ann.command("hold").await.unwrap();
    read_until(&mut ann, |c| c.ticking().is_some_and(|(_, frozen)| frozen)).await;
    scene::block(&instance, [1, 63, 0], "redstone_block");
    passes(&mut ann, [1, 63, 0], "redstone_block").await;
    // One tick: the piston starts, and the chest is on its way while the game stands still.
    ann.command("walk 1").await.unwrap();
    read_until(&mut ann, |c| c.step() == Some(1)).await;
    seen(&mut ann, 1_000).await;
    let mut bob = joined(&instance, "Bob").await;
    read_until(&mut bob, |c| told(c).is_some()).await;
    let data = told(&bob).expect("the moving block");
    assert!(data.contains("blockState"), "{data}");
    assert!(!data.contains("orewyn:carried"), "{data}");
    instance.shutdown().await;
}

/// What `client` was told of the data of the block that moves to (4, 63, 0).
fn told(client: &TestClient) -> Option<String> {
    let (_, data) = client.block_entity_at(4, 63, 0)?;
    data.map(|data| format!("{data:?}"))
}

/// `test:hands` cancels `orewyn:block/piston` for a move that reaches west of x = 0.
#[tokio::test]
async fn a_cancelled_piston_event_stops_a_claimed_piston() {
    logs::capture();
    let packages = packages_of(&["orewyn_test_pistons", "orewyn_test_clients"]);
    let dir = scene::add(only_in(packages, "test:hands"));
    let instance = start_plugins(&dir, &world("creative", 0.5, None)).await;
    let mut ann = joined(&instance, "Ann").await;
    // Both push a stone east, the western one as far as x = -3.
    for x in [-5, 2] {
        scene::block(&instance, [x, 63, 0], "piston[facing=east]");
        scene::block(&instance, [x + 1, 63, 0], "stone");
        scene::block(&instance, [x - 1, 63, 0], "redstone_block");
    }
    passes(&mut ann, [4, 63, 0], "stone").await;
    let still = [(-5, "piston[facing=east]"), (-4, "stone"), (-3, "air")];
    let still = still.map(|(x, block)| (x, state_of(block)));
    stays(&mut ann, 2_000, |c| {
        still
            .iter()
            .all(|&(x, state)| c.block_at(x, 63, 0) == state)
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_piston_pushes_a_mob_out_of_the_way() {
    let (_dir, instance, mut ann) = start().await;
    scene::block(&instance, [2, 63, 0], "piston[facing=east]");
    scene::block(&instance, [3, 63, 0], "stone");
    // A pig without AI stands where the stone arrives, so only the piston moves it.
    ann.client.move_to(4.5, 63.0, 2.5).await.unwrap();
    scene::summon(&instance, "pig", [4.5, 63.0, 0.5], "{NoAI:1b}");
    let pig = |ann: &Player| ann.client.entities().map(|e| e.position.0).next();
    for _ in 0..100 {
        if pig(&ann).is_some() {
            break;
        }
        ann.wait(100).await;
    }
    assert_eq!(pig(&ann), Some(4.5), "{:#?}", logs::lines());
    scene::block(&instance, [1, 63, 0], "redstone_block");

    passes(&mut ann.client, [4, 63, 0], "stone").await;
    // Half a pig past the stone, which ends at 5.
    for _ in 0..100 {
        if pig(&ann).is_some_and(|x| x >= 5.4) {
            break;
        }
        ann.wait(100).await;
    }
    let at = pig(&ann);
    assert!(at.is_some_and(|x| x >= 5.4), "the pig is at {at:?}");
    instance.shutdown().await;
}
