//! Players and items press pressure plates and tripwires, and clients see and hear it; a
//! comparator reads both halves of a large chest.

mod dripleaves;
mod mobs;
mod passing;

use crate::bows::shoot;
use crate::common;
use crate::common::clock;
use crate::sounds::{heard, sound, start_three};

use common::building::{HOTBAR, assert_blocks, dig, item, joined, passes, start, state_of, world};
use common::inventory::Player;
use common::movement::PATIENCE;
use common::worlds::{seen, seen_for_ticks, stays};

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{ContainerInput, PlayerActionKind};
use orewyn::tools::testclient::{Seen, TestClient};

/// Waits until the client sees `want` at `at`, and returns the sounds it heard by then.
async fn becomes(client: &mut TestClient, at: [i32; 3], want: &str) -> Vec<Seen> {
    let want = state_of(want);
    let [x, y, z] = at;
    let mut got = Vec::new();
    let deadline = clock::now() + PATIENCE;
    while client.block_at(x, y, z) != want && clock::now() < deadline {
        got.extend(seen(client, 100).await);
    }
    assert_blocks(client, &[(at, want)]);
    got.extend(heard(client).await);
    got.retain(|s| matches!(s, Seen::Sound(..)));
    got
}

fn commands(instance: &Instance, lines: &[&str]) {
    for line in lines {
        instance.command(line);
    }
}

#[tokio::test]
async fn a_player_presses_a_plate_down_and_it_comes_up() {
    let (instance, [mut ann, mut bob, _carl]) = start_three().await;
    commands(
        &instance,
        &[
            "setblock 3 63 2 stone_pressure_plate",
            "setblock 4 63 2 redstone_lamp",
        ],
    );
    becomes(&mut bob, [4, 63, 2], "redstone_lamp").await;
    let middle = (3.5, 63.5, 2.5);

    ann.move_to(3.5, 63.0, 2.5).await.unwrap();
    let got = becomes(&mut bob, [3, 63, 2], "stone_pressure_plate[powered=true]").await;
    assert_eq!(
        got,
        [sound(
            "block.stone_pressure_plate.click_on",
            middle,
            1.0,
            1.0
        )]
    );
    becomes(&mut bob, [4, 63, 2], "redstone_lamp[lit=true]").await;

    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    let got = becomes(&mut bob, [3, 63, 2], "stone_pressure_plate").await;
    assert_eq!(
        got,
        [sound(
            "block.stone_pressure_plate.click_off",
            middle,
            1.0,
            1.0
        )]
    );
    becomes(&mut bob, [4, 63, 2], "redstone_lamp").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_item_presses_a_wooden_plate_and_not_a_stone_one() {
    let (instance, [mut ann, mut bob, _carl]) = start_three().await;
    commands(
        &instance,
        &[
            "setblock 3 63 2 oak_pressure_plate",
            "setblock 3 63 4 stone_pressure_plate",
        ],
    );
    for (z, sequence, plate) in [(2, 1, "oak"), (4, 2, "stone")] {
        // Ann throws the item while standing in the plate and leaves before she can pick it up.
        let middle = f64::from(z) + 0.5;
        ann.move_to(3.5, 63.0, middle).await.unwrap();
        ann.set_creative_slot(HOTBAR, item("stone")).await.unwrap();
        ann.select_slot(HOTBAR - 36).await.unwrap();
        ann.look(0.0, 90.0).await.unwrap();
        dig(&mut ann, PlayerActionKind::DropItem, [0, 0, 0], sequence).await;
        let down = format!("{plate}_pressure_plate[powered=true]");
        passes(&mut bob, [3, 63, z], &down).await;
        ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    }
    // The plate that only the player pressed comes up. The other one, which Ann left first,
    // is looked at again within 20 ticks of that.
    becomes(&mut bob, [3, 63, 4], "stone_pressure_plate").await;
    seen_for_ticks(&instance, &mut bob, 20).await;
    assert_blocks(
        &bob,
        &[
            ([3, 63, 2], state_of("oak_pressure_plate[powered=true]")),
            ([3, 63, 4], state_of("stone_pressure_plate")),
        ],
    );
    instance.shutdown().await;
}

/// Two hooks on stone with three tripwires between them, and a lamp behind one.
const LINE: [&str; 8] = [
    "setblock 1 63 3 stone",
    "setblock 7 63 3 stone",
    "setblock 8 63 3 redstone_lamp",
    "setblock 2 63 3 tripwire_hook[facing=east]",
    "setblock 6 63 3 tripwire_hook[facing=west]",
    "setblock 3 63 3 tripwire",
    "setblock 4 63 3 tripwire",
    "setblock 5 63 3 tripwire",
];
const HOOK: [i32; 3] = [6, 63, 3];
const LAMP: [i32; 3] = [8, 63, 3];

#[tokio::test]
async fn a_player_who_walks_into_a_tripwire_powers_its_hooks() {
    let (instance, [mut ann, mut bob, _carl]) = start_three().await;
    commands(&instance, &LINE);
    becomes(&mut bob, HOOK, "tripwire_hook[facing=west,attached=true]").await;

    ann.move_to(4.5, 63.0, 3.5).await.unwrap();
    let got = becomes(
        &mut bob,
        HOOK,
        "tripwire_hook[facing=west,attached=true,powered=true]",
    )
    .await;
    let click = |name, x, pitch| sound(name, (x, 63.5, 3.5), 0.4, pitch);
    assert!(
        got.contains(&click("block.tripwire.click_on", 6.5, 0.6)),
        "{got:?}"
    );
    becomes(&mut bob, LAMP, "redstone_lamp[lit=true]").await;

    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    becomes(&mut bob, HOOK, "tripwire_hook[facing=west,attached=true]").await;
    becomes(&mut bob, LAMP, "redstone_lamp").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn shears_cut_a_tripwire_without_a_signal() {
    let (instance, [mut ann, mut bob, _carl]) = start_three().await;
    commands(&instance, &LINE);
    becomes(&mut bob, HOOK, "tripwire_hook[facing=west,attached=true]").await;

    ann.set_creative_slot(HOTBAR, item("shears")).await.unwrap();
    ann.select_slot(HOTBAR - 36).await.unwrap();
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [4, 63, 3], 1).await;
    let got = becomes(&mut bob, HOOK, "tripwire_hook[facing=west]").await;
    assert!(
        got.iter()
            .all(|s| *s != sound("block.tripwire.click_on", (6.5, 63.5, 3.5), 0.4, 0.6)),
        "{got:?}"
    );
    assert_blocks(&bob, &[(LAMP, state_of("redstone_lamp"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_comparator_reads_both_halves_of_a_large_chest() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("give Ann chest 2");
    ann.until(|p| p.own.total(item("chest")) == 2).await;
    ann.use_on([2, 62, 2]).await;
    ann.use_on([3, 62, 2]).await;
    commands(
        &instance,
        &[
            "setblock 2 63 3 comparator[facing=north]",
            "setblock 2 63 4 redstone_lamp",
            "give Ann stone 64",
        ],
    );
    ann.until(|p| p.own.total(item("stone")) == 64).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on([3, 63, 2]).await;
    // The stack fills the right half; the comparator is next to the left one.
    ann.click(ann.window(), 81, 0, ContainerInput::QuickMove)
        .await;
    passes(&mut ann.client, [2, 63, 4], "redstone_lamp[lit=true]").await;
    assert_blocks(
        &ann.client,
        &[([2, 63, 4], state_of("redstone_lamp[lit=true]"))],
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn an_arrow_hits_a_target_and_holds_a_wooden_button_down() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    commands(
        &instance,
        &[
            "setblock 3 63 0 target",
            "setblock 4 63 0 redstone_lamp",
            "setblock 0 63 3 oak_button[face=floor]",
            "setblock 0 63 4 redstone_lamp",
            "give Ann bow 1",
        ],
    );
    becomes(&mut ann, [0, 63, 4], "redstone_lamp").await;

    // East and a little down, to the middle of the target's side.
    shoot(&mut ann, (-90.0, 22.0), 1100).await;
    becomes(&mut ann, [4, 63, 0], "redstone_lamp[lit=true]").await;
    becomes(&mut ann, [4, 63, 0], "redstone_lamp").await;

    // South, into the button on the floor.
    shoot(&mut ann, (0.0, 27.5), 1100).await;
    let down = "oak_button[face=floor,powered=true]";
    becomes(&mut ann, [0, 63, 3], down).await;
    // Longer than a press without an arrow lasts.
    let held = |c: &TestClient| c.block_at(0, 63, 3) == state_of(down);
    stays(&mut ann, 2500, held).await;
    instance.shutdown().await;
}
