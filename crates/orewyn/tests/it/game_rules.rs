//! `gamerule`: the rules of a world are asked and set, saved in `game_rules.dat`, and change
//! what a client observes (milestone 0.5.2). The rules of blocks and fluids are tested in
//! `orewyn-vanilla`, those of portals beside the portals.

use crate::common;

use common::building::{assert_blocks, joined, start, state, world};
use common::inventory::{Player, some};
use common::logs;
use common::movement::{PATIENCE, setbacks, teleport, walk_until};
use common::worlds::{nothing_for, seen, stays, until};
use orewyn::instance::Instance;
use orewyn::storage::anvil::WorldFolder;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;
use orewyn::tools::testclient::{Seen, TestClient};
use orewyn_shared::world::game_rules::{KEEP_INVENTORY, RANDOM_TICK_SPEED};

/// Runs a console line and says whether it was answered; the client reads on until it is.
pub(crate) async fn answers(
    instance: &Instance,
    client: &mut TestClient,
    line: &str,
    answer: &str,
) -> bool {
    let from = logs::lines().len();
    instance.command(line);
    let read = async |c: &mut TestClient, _| Ok(seen(c, 100).await);
    let answered = |_: &[Seen]| logs::has_line_since(from, &[answer]);
    until(client, read, answered).await;
    logs::has_line_since(from, &[answer])
}

/// The game time and the day time of the first update after the game time `game`.
async fn time_after(client: &mut TestClient, game: i64) -> (i64, i64) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        seen(client, 100).await;
        if let Some(time) = client.time().filter(|time| time.0 > game) {
            return time;
        }
        let late = tokio::time::Instant::now() >= deadline;
        assert!(!late, "no time after {game}: {:?}", client.time());
    }
}

#[tokio::test]
async fn a_rule_is_asked_set_refused_and_saved() {
    let dir = tempfile::tempdir().unwrap();
    let extra = world("creative", 0.5, Some(dir.path()));
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    for (line, answer) in [
        (
            "gamerule keep_inventory",
            "minecraft:keep_inventory is currently set to: false",
        ),
        (
            "gamerule keep_inventory true",
            "minecraft:keep_inventory is now set to: true",
        ),
        (
            "gamerule minecraft:random_tick_speed 7",
            "random_tick_speed is now set to: 7",
        ),
        ("gamerule keep_inventory 3", "Invalid boolean"),
        (
            "gamerule max_snow_accumulation_height 9",
            "9 is out of range",
        ),
        ("gamerule daylight true", "Unknown game rule: daylight"),
    ] {
        assert!(answers(&instance, &mut ann, line, answer).await, "{line}");
    }
    drop(ann);
    instance.shutdown().await;
    let saved = WorldFolder::new(dir.path())
        .read_game_rules()
        .unwrap()
        .unwrap();
    assert!(saved.bool(KEEP_INVENTORY));
    assert_eq!(saved.int(RANDOM_TICK_SPEED), 7);
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let kept = "keep_inventory is currently set to: true";
    assert!(answers(&instance, &mut ann, "gamerule keep_inventory", kept).await);
    instance.shutdown().await;
}

#[tokio::test]
async fn advance_time_stops_the_day_and_max_block_modifications_limits_fill() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let stopped = "advance_time is now set to: false";
    assert!(answers(&instance, &mut ann, "gamerule advance_time false", stopped).await);
    // The next update is one of the stopped day, and the last is 30 ticks after it.
    let known = ann.time().map_or(0, |time| time.0);
    let (game, day) = time_after(&mut ann, known).await;
    let (later, same) = time_after(&mut ann, game + 29).await;
    assert!(later > game && same == day, "{game} {later} {day} {same}");

    instance.command("gamerule max_block_modifications 4");
    let refused = "maximum 4, but specified 8";
    assert!(answers(&instance, &mut ann, "fill 2 63 2 3 64 3 stone", refused).await);
    assert_blocks(&ann, &[([2, 63, 2], state("air"))]);
    stays(&mut ann, 400, |c| c.block_at(2, 63, 2) == state("air")).await;
    instance.shutdown().await;
}

/// Jumps 25 blocks in one move, high above the ground, and is set back.
async fn is_set_back(client: &mut TestClient, x: f64) {
    let got = walk_until(client, &[[x + 25.0, 100.0, 0.5]], teleport).await;
    assert!(!setbacks(client, &got).await.is_empty(), "{got:?}");
}

/// Jumps as far, and is let be.
async fn goes(client: &mut TestClient, x: &mut f64) {
    *x += 25.0;
    client.move_to(*x, 100.0, 0.5).await.unwrap();
    nothing_for(client, 600, teleport).await;
}

/// Gives Ann, who has nothing, an elytra, which she puts on with a shift click.
async fn put_on_elytra(instance: &Instance, client: TestClient) -> TestClient {
    let mut ann = Player::new(client);
    instance.command("give Ann elytra");
    ann.until(|p| p.own.at(36) == some("elytra", 1)).await;
    ann.click(0, 36, 0, ContainerInput::QuickMove).await;
    ann.until(|p| p.own.at(6) == some("elytra", 1)).await;
    ann.client
}

#[tokio::test]
async fn the_movement_checks_can_be_turned_off() {
    let extra = format!(
        "{}physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\n",
        world("survival", 0.5, None)
    );
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("tp Ann 0.5 100 0.5");
    let got = walk_until(&mut ann, &[], teleport).await;
    setbacks(&mut ann, &got).await;
    let mut x = 0.5;
    is_set_back(&mut ann, x).await;
    let off = "player_movement_check is now set to: false";
    let line = "gamerule player_movement_check false";
    assert!(answers(&instance, &mut ann, line, off).await);
    goes(&mut ann, &mut x).await;

    // Gliding has a rule of its own.
    let mut ann = put_on_elytra(&instance, ann).await;
    ann.glide().await.unwrap();
    is_set_back(&mut ann, x).await;
    let off = "elytra_movement_check is now set to: false";
    let line = "gamerule elytra_movement_check false";
    assert!(answers(&instance, &mut ann, line, off).await);
    ann.glide().await.unwrap();
    goes(&mut ann, &mut x).await;
    instance.shutdown().await;
}
