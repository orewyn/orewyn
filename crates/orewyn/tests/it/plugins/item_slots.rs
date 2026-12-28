//! `host:inventory`: a plugin reads and sets every slot that `/item` names, of a player, a
//! mob, an item entity, a minecart, a stand and a frame (ADR-0756).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};
use tokio::time::Instant;

use crate::common::building::{joined, providers};
use crate::common::plugins;

/// Runs `line` until `ann` is told `wanted`: a change shows from the tick after it.
async fn read(ann: &mut TestClient, line: &str, wanted: &str) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        ann.command(line).await.unwrap();
        let seen = ann.seen_for(Duration::from_millis(300)).await.unwrap();
        let told: Vec<_> = seen
            .iter()
            .filter_map(|s| match s {
                Seen::Message(m) => Some(m.as_str()),
                _ => None,
            })
            .collect();
        if told.contains(&wanted) {
            return;
        }
        assert!(Instant::now() < deadline, "{line}: {wanted}: {told:?}");
    }
}

async fn run(ann: &mut TestClient, lines: &[&str]) {
    for line in lines {
        ann.command(line).await.unwrap();
    }
}

#[tokio::test]
async fn a_plugin_reads_and_sets_every_item_slot() {
    let dir = plugins::package_of("orewyn_test_slots");
    let extra = "gamemode = \"creative\"\n[worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\n\
                 spawn = [0.5, 63.0, 0.5]\n";
    let config = plugins::config(&dir, extra);
    let flat = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &flat);
    let instance = instance.await.unwrap();
    let mut ann = joined(&instance, "Ann").await;
    instance.command("op Ann");

    // A player: 36 of the inventory, 6 worn and held, 4 of the grid, the cursor and the
    // 27 of the ender chest.
    run(
        &mut ann,
        &[
            "slot Ann enderchest.26 diamond",
            "slot Ann player.cursor emerald",
            "slot Ann player.crafting.3 stick",
            "slot Ann inventory.0 stone",
            "slot Ann armor.head iron_helmet",
        ],
    )
    .await;
    let held = "74 slots: armor.head=minecraft:iron_helmet player.cursor=minecraft:emerald \
                container.9=minecraft:stone player.crafting.3=minecraft:stick \
                enderchest.26=minecraft:diamond";
    read(&mut ann, "slots Ann", held).await;

    // A mob: its gear with the body and the saddle, and what a villager carries.
    instance.command("summon villager 3.5 63 0.5 {NoAI:1b}");
    let villager = "@e[type=villager]";
    run(
        &mut ann,
        &[
            &format!("slot {villager} saddle saddle"),
            &format!("slot {villager} armor.body wolf_armor"),
            &format!("slot {villager} villager.3 bread"),
        ],
    )
    .await;
    let held = "16 slots: armor.body=minecraft:wolf_armor saddle=minecraft:saddle \
                villager.3=minecraft:bread";
    read(&mut ann, &format!("slots {villager}"), held).await;

    // An item entity.
    instance
        .command("summon item 6.5 63 0.5 {Item:{id:'minecraft:dirt',count:2},PickupDelay:32767}");
    run(&mut ann, &["slot @e[type=item] contents gold_ingot"]).await;
    let held = "1 slots: container.0=minecraft:gold_ingot";
    read(&mut ann, "slots @e[type=item]", held).await;

    // A minecart, a stand and a frame, which no selector names.
    instance.command("summon chest_minecart 0.5 63 4.5");
    instance.command("summon armor_stand 2.5 63 4.5");
    instance.command("summon item_frame 4 63 4 {Facing:1b}");
    let cases = [
        ("chest_minecart", "container.26", 27, "container.26"),
        ("armor_stand", "weapon", 6, "weapon.mainhand"),
        ("item_frame", "contents", 1, "container.0"),
    ];
    for (kind, slot, size, named) in cases {
        let line = format!("slots-placed {kind}");
        read(&mut ann, &line, &format!("{size} slots: ")).await;
        run(&mut ann, &[&format!("slot-placed {kind} {slot} apple")]).await;
        let held = format!("{size} slots: {named}=minecraft:apple");
        read(&mut ann, &line, &held).await;
    }
    instance.shutdown().await;
}
