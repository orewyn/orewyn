//! `host:inventory`: a plugin reads and sets every slot that `/item` names, of a player, a
//! mob, an item entity, a minecart, a stand and a frame (ADR-0758).

use crate::common::clock;
use crate::common::clock::InGame;
use crate::common::clock::count_ticks;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::building::{joined, providers};
use crate::common::inventory::Player;
use crate::common::plugins;
use crate::mobs_hurt::{next, spawned};

/// Runs `line` until `ann` is told `wanted`: a change shows from the tick after it.
async fn read(ann: &mut TestClient, line: &str, wanted: &str) {
    let deadline = clock::now() + Duration::from_secs(30);
    loop {
        ann.command(line).await.unwrap();
        let seen = ann.seen_in(Duration::from_millis(300)).await.unwrap();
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
        assert!(clock::now() < deadline, "{line}: {wanted}: {told:?}");
    }
}

async fn run(ann: &mut TestClient, lines: &[&str]) {
    for line in lines {
        ann.command(line).await.unwrap();
    }
}

#[tokio::test]
async fn a_plugin_reads_and_sets_every_item_slot() {
    let dir = scene::add(plugins::package_of("orewyn_test_slots"));
    // The test makes an operator, and the default file would land in the checkout.
    let ops = dir.path.join("ops.json").display().to_string();
    let extra = format!(
        "ops-file = {ops:?}\ngamemode = \"creative\"\n[worlds.\"orewyn:world\"]\n\
         generator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\n"
    );
    let config = plugins::config(&dir, &extra);
    let flat = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &flat);
    let instance = instance.await.inspect(count_ticks).unwrap();
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("op Ann");
    of_a_player(&mut ann.client).await;
    of_mobs_and_items(&instance, &mut ann.client).await;
    of_placed_entities_and_carts(&mut ann).await;
    instance.shutdown().await;
}

/// 36 of the inventory, 6 worn and held, 4 of the grid, the cursor and the 27 of the ender
/// chest.
async fn of_a_player(ann: &mut TestClient) {
    run(
        ann,
        &[
            "slot Ann enderchest.26 diamond",
            "slot Ann player.cursor emerald",
            "slot Ann player.crafting.3 stick",
            "slot Ann inventory.0 stone",
            "slot Ann armor.head iron_helmet",
        ],
    )
    .await;
    let held = "74 slots: container.9=minecraft:stone armor.head=minecraft:iron_helmet \
                player.cursor=minecraft:emerald player.crafting.3=minecraft:stick \
                enderchest.26=minecraft:diamond";
    read(ann, "slots Ann", held).await;
}

/// A mob has its gear with the body and the saddle, and what a villager carries. A stand of
/// `/summon` has six slots, and an item entity one.
async fn of_mobs_and_items(instance: &Instance, ann: &mut TestClient) {
    scene::summon(instance, "villager", [3.5, 63.0, 0.5], "{NoAI:1b}");
    next(ann, |s| !spawned(s, "villager").is_empty()).await;
    let villager = "@e[type=villager]";
    run(
        ann,
        &[
            &format!("slot {villager} saddle saddle"),
            &format!("slot {villager} armor.body wolf_armor"),
            &format!("slot {villager} villager.3 bread"),
        ],
    )
    .await;
    let held = "16 slots: armor.body=minecraft:wolf_armor saddle=minecraft:saddle \
                villager.3=minecraft:bread";
    read(ann, &format!("slots {villager}"), held).await;

    scene::summon(instance, "armor_stand", [-3.5, 63.0, 0.5], "");
    next(ann, |s| !spawned(s, "armor_stand").is_empty()).await;
    let stand = "@e[type=armor_stand]";
    run(ann, &[&format!("slot {stand} armor.head carved_pumpkin")]).await;
    let held = "6 slots: armor.head=minecraft:carved_pumpkin";
    read(ann, &format!("slots {stand}"), held).await;

    run(ann, &["slots-spawn"]).await;
    let item = "@e[type=item]";
    read(
        ann,
        &format!("slots {item}"),
        "1 slots: container.0=minecraft:dirt",
    )
    .await;
    run(ann, &[&format!("slot {item} contents gold_ingot")]).await;
    let held = "1 slots: container.0=minecraft:gold_ingot";
    read(ann, &format!("slots {item}"), held).await;
}

/// What no selector names: the cart of `slots-spawn`, and a stand and a frame that a player
/// places.
async fn of_placed_entities_and_carts(ann: &mut Player) {
    for (item, at) in [("armor_stand", [2, 62, 2]), ("item_frame", [-2, 62, 2])] {
        let give = format!("slot Ann hotbar.0 {item}");
        run(&mut ann.client, &[&give]).await;
        ann.wait(300).await;
        ann.use_on(at).await;
    }
    let cases = [
        ("chest_minecart", "container.26", 27, "container.26"),
        ("armor_stand", "weapon", 6, "weapon.mainhand"),
        ("item_frame", "contents", 1, "container.0"),
    ];
    for (kind, slot, size, named) in cases {
        let line = format!("slots-placed {kind}");
        read(&mut ann.client, &line, &format!("{size} slots: ")).await;
        let set = format!("slot-placed {kind} {slot} apple");
        run(&mut ann.client, &[&set]).await;
        let held = format!("{size} slots: {named}=minecraft:apple");
        read(&mut ann.client, &line, &held).await;
    }
}
