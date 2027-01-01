//! `break-entity`: a boat, a minecart and an end crystal in an explosion (issue #3137).

use crate::common::scene;
use orewyn::tools::testclient::Other;

use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, ContainerInput, InteractionHand,
};

use super::told;
use super::unprompted::{Scene, scene, step_back, watch};
use crate::common::building::{HOTBAR, item};
use crate::common::inventory::some;
use crate::common::mobs::{dropped, removed, spawned};
use crate::common::worlds::{entity_kind, others_until};
use crate::minecarts::open;

/// The event that lights a TNT cart.
const LIT: i8 = 70;
const KINDS: [&str; 4] = [
    "oak_chest_boat",
    "chest_minecart",
    "tnt_minecart",
    "end_crystal",
];

/// The ID of the last entity of `kind` that `got` saw appear.
fn last(got: &[Other], kind: &str) -> i32 {
    let wanted = entity_kind(kind);
    let found = got.iter().rev().find_map(|o| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("no {kind}: {got:?}"))
}

/// Ann uses `item` on top of `block`, and sees an entity of `kind` appear.
async fn set_down(s: &mut Scene, kind: &str, block: [i32; 3], sequence: i32) -> i32 {
    let client = &mut s.ann.client;
    client.set_creative_slot(HOTBAR, item(kind)).await.unwrap();
    client
        .use_item_on(block, BlockFace::Up, sequence)
        .await
        .unwrap();
    // A boat goes down where the player looks, not on the block that is used.
    if kind.ends_with("boat") {
        client
            .use_item(InteractionHand::MainHand, (-90.0, 30.0), sequence + 1)
            .await
            .unwrap();
    }
    let got = others_until(client, |got| spawned(got, kind) > 0).await;
    last(&got, kind)
}

/// Opens the chest of the vehicle `id` and puts an apple in it.
async fn fill_chest(s: &mut Scene, id: i32) {
    let client = &mut s.ann.client;
    let apple = client.set_creative_slot(HOTBAR + 1, item("apple"));
    apple.await.unwrap();
    // Sneaking opens a boat instead of getting in.
    client.sneak(true).await.unwrap();
    open(&mut s.ann, id).await;
    // The second slot of the hotbar is slot 55 of this screen.
    s.ann
        .click(s.ann.window(), 55, 0, ContainerInput::QuickMove)
        .await;
    s.ann.until(|p| p.screen().at(0) == some("apple", 1)).await;
    s.ann.close().await;
    s.ann.client.sneak(false).await.unwrap();
}

/// Has Ann set down one of each, the chests with an apple, and returns their IDs.
async fn vehicles(s: &mut Scene) -> [i32; 4] {
    scene::gamemode(&s.instance, "Ann", "creative");
    scene::block(&s.instance, [-2, 63, 0], "rail");
    scene::block(&s.instance, [-1, 63, 2], "rail");
    scene::block(&s.instance, [3, 62, 3], "obsidian");
    // What is on its way about the blocks and the mode.
    s.ann.wait(500).await;
    let ids = [
        set_down(s, KINDS[0], [3, 62, 0], 11).await,
        set_down(s, KINDS[1], [-2, 63, 0], 13).await,
        set_down(s, KINDS[2], [-1, 63, 2], 14).await,
        set_down(s, KINDS[3], [3, 62, 3], 15).await,
    ];
    for id in &ids[..2] {
        fill_chest(s, *id).await;
    }
    ids
}

fn light_tnt(s: &Scene) {
    scene::block(&s.instance, [1, 63, 0], "tnt");
    scene::block(&s.instance, [1, 63, -1], "redstone_block");
}

fn lit(got: &[Other], cart: i32) -> bool {
    got.contains(&Other::Signalled(cart, LIT))
}

fn kept(got: &[Other], ids: [i32; 4]) {
    for id in ids {
        assert!(!removed(got, id), "{id}: {got:?}");
    }
    assert!(!lit(got, ids[2]), "{got:?}");
    let found = dropped(got);
    for name in ["oak_chest_boat", "chest_minecart", "tnt_minecart", "apple"] {
        assert!(!found.contains(&item(name)), "{name}: {got:?}");
    }
}

#[tokio::test]
async fn kept_vehicles_and_crystals_outlast_tnt_that_no_player_lit() {
    let mut s = scene("test:entity-acts-guard").await;
    let ids = vehicles(&mut s).await;
    step_back(&s);
    light_tnt(&s);
    let asked = KINDS.map(|kind| format!("kept explosion all {kind}"));
    told(&mut s.ann, &asked.each_ref().map(String::as_str)).await;
    let got = watch(&mut s, |_| true).await;
    kept(&got, ids);
    s.instance.shutdown().await;
}

#[tokio::test]
async fn kept_vehicles_and_crystals_outlast_an_explosion_that_a_player_caused() {
    let mut s = scene("test:entity-acts-guard").await;
    scene::gamemode(&s.instance, "Ann", "creative");
    scene::gamemode(&s.instance, "Bob", "creative");
    // Ann hits one more crystal, whose explosion is then theirs.
    scene::block(&s.instance, [0, 62, -2], "obsidian");
    s.ann.wait(500).await;
    let own = set_down(&mut s, "end_crystal", [0, 62, -2], 10).await;
    let ids = vehicles(&mut s).await;
    s.ann.client.attack(own).await.unwrap();
    let asked = KINDS.map(|kind| format!("kept explosion all {kind} by a player"));
    told(&mut s.ann, &asked.each_ref().map(String::as_str)).await;
    let got = watch(&mut s, |_| true).await;
    kept(&got, ids);
    s.instance.shutdown().await;
}

#[tokio::test]
async fn what_no_plugin_keeps_from_an_explosion_is_harmed() {
    let mut s = scene("test:entity-acts-see").await;
    let ids = vehicles(&mut s).await;
    step_back(&s);
    light_tnt(&s);
    let got = watch(&mut s, |got| {
        lit(got, ids[2]) && [0, 1, 3].iter().all(|&i| removed(got, ids[i]))
    })
    .await;
    let found = dropped(&got);
    for name in ["oak_chest_boat", "chest_minecart", "apple"] {
        assert!(found.contains(&item(name)), "{name}: {got:?}");
    }
    s.instance.shutdown().await;
}
