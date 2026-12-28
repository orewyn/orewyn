//! A plugin moves blocks over ticks: `test:pistons` pushes a chest, which a client sees slide
//! and arrive with its items
//! ([ADR-0785](../../../../../docs/adr/ADR-0785-plugins-move-blocks-over-ticks.md)).

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::Seen;

use crate::common::building::{joined, passes, registry_id, start_plugins, world};
use crate::common::inventory::{Player, some};
use crate::common::logs;
use crate::common::plugins::{Dir, stage};

async fn start() -> (Dir, Instance, Player) {
    logs::capture();
    let manifest = "id = \"test:pistons\"\nversion = \"1.0.0\"\n\
        [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:log/write\", \"host:worlds/read\"]\n\
        [blocks]\n\"minecraft:piston\" = [\"neighbour-change\", \"block-event\"]\n\
        \"minecraft:moving_piston\" = [\"moving-tick\"]\n"
        .to_owned();
    let dir = stage(&[("orewyn_test_pistons", &[manifest])]);
    let instance = start_plugins(&dir, &world("creative", 0.5, None)).await;
    let ann = Player::new(joined(&instance, "Ann").await);
    (dir, instance, ann)
}

#[tokio::test]
async fn a_claimed_piston_slides_a_chest_that_keeps_its_items_and_pushes_an_item() {
    let (_dir, instance, mut ann) = start().await;
    instance.command("setblock 2 63 0 piston[facing=east]");
    instance.command("setblock 3 63 0 chest{Items:[{Slot:0b,id:\"minecraft:diamond\",count:3}]}");
    instance.command("summon item 4.5 63 0.5 {Item:{id:\"minecraft:emerald\",count:1}}");
    ann.wait(500).await;
    instance.command("setblock 1 63 0 redstone_block");

    // The block event is what makes a client slide the blocks.
    let got = ann.client.seen_for(Duration::from_secs(2)).await.unwrap();
    let block = registry_id("block", "piston");
    let slid = Seen::BlockEvent((2, 63, 0), 0, 5, block);
    assert!(got.contains(&slid), "{got:?} {:#?}", logs::lines());
    passes(&mut ann.client, [4, 63, 0], "chest").await;
    passes(&mut ann.client, [3, 63, 0], "air").await;
    passes(
        &mut ann.client,
        [2, 63, 0],
        "piston[facing=east,extended=true]",
    )
    .await;

    // The item that stood where the chest arrives was pushed out of its way.
    for _ in 0..100 {
        if ann.client.entities().any(|e| e.position.0 >= 5.0) {
            break;
        }
        ann.wait(100).await;
    }
    assert!(
        ann.client.entities().any(|e| e.position.0 >= 5.0),
        "{:#?}",
        logs::lines()
    );

    ann.client.select_slot(8).await.unwrap();
    ann.use_on([4, 63, 0]).await;
    assert_eq!(ann.screen().at(0), some("diamond", 3));
    instance.shutdown().await;
}
