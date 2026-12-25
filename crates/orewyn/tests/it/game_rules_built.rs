//! The game rules `limited_crafting`, `max_command_forks` and `global_sound_events`, as a
//! client sees them (issue #1070).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use orewyn::tools::testclient::protocol::generated::types::{BlockFace, ContainerInput};
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use crate::portals::ring;
use common::building::{joined, start, world};
use common::inventory::{Player, some};
use common::lists::{Lists, run};
use common::portals::{click, save};
use common::worlds::{message, seen};

/// The level event of an end portal that opens.
const END_PORTAL: i32 = 1038;

#[tokio::test]
async fn limited_crafting_makes_only_unlocked_recipes_and_tells_the_client() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut client = joined(&instance, "Ann").await;
    instance.command("gamerule limited_crafting true");
    let told = seen(&mut client, 500).await;
    assert!(told.contains(&Seen::LimitedCrafting(true)), "{told:?}");
    let mut ann = Player::new(client);
    instance.command("give Ann oak_log 2");
    ann.wait(500).await;
    // The log unlocks the planks, as their advancement rewards them: lock them again.
    instance.command("recipe take Ann *");
    ann.wait(300).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.wait(400).await;
    assert_eq!(ann.own.at(1), some("oak_log", 2));
    assert_eq!(ann.own.at(0), None);
    // A click on the empty output takes nothing.
    ann.click(0, 0, 0, ContainerInput::Pickup).await;
    ann.wait(400).await;
    assert_eq!(ann.own.at(1), some("oak_log", 2));

    instance.command("recipe give Ann oak_planks");
    ann.wait(300).await;
    // Any change of the grid shows what it makes now.
    ann.click(0, 1, 1, ContainerInput::Pickup).await;
    ann.wait(400).await;
    assert_eq!(ann.own.at(0), some("oak_planks", 4));

    instance.command("gamerule limited_crafting false");
    let told = seen(&mut ann.client, 500).await;
    assert!(told.contains(&Seen::LimitedCrafting(false)), "{told:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn max_command_forks_bounds_the_sources_of_a_line() {
    let lists = Lists::new("command-forks");
    let config = format!("{}{}", lists.toml(), world("creative", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let _bob = joined(&instance, "Bob").await;
    seen(&mut ann, 500).await;
    // One source takes the step and two run the command: three in all.
    let line = "execute as @a run say x";
    instance.command("gamerule max_command_forks 2");
    let said = run(&mut ann, line).await;
    let refused = message("Too many command forks (maximum 2)");
    assert!(said.contains(&refused), "{said:?}");
    instance.command("gamerule max_command_forks 3");
    let said = run(&mut ann, line).await;
    assert!(said.contains(&message("[Bob] x")), "{said:?}");
    instance.shutdown().await;
}

/// Opens an end portal beside Ann while Bob is far away, and says whether each of them
/// heard it as a global event.
async fn open_portal(rule: bool) -> (Option<bool>, Option<bool>) {
    let dir = tempfile::tempdir().unwrap();
    let config = save(&dir.path().join("world"), "creative");
    let instance = common::portals::start(&config).await;
    instance.command(&format!("gamerule global_sound_events {rule}"));
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    instance.command("tp Bob 500 70 500");
    seen(&mut bob, 500).await;
    open(&mut ann).await;
    let heard = |got: &[Seen]| {
        got.iter().find_map(|s| match s {
            Seen::LevelEvent(END_PORTAL, _, _, global) => Some(*global),
            _ => None,
        })
    };
    let near = seen(&mut ann, 800).await;
    let far = seen(&mut bob, 800).await;
    instance.shutdown().await;
    (heard(&near), heard(&far))
}

async fn open(ann: &mut TestClient) {
    for ([x, y, z], yaw) in ring() {
        ann.look(yaw, 45.0).await.unwrap();
        click(ann, "end_portal_frame", [x, y - 1, z], BlockFace::Up).await;
    }
    let eyes = ring();
    let ((last, _), first) = eyes.split_last().unwrap();
    for (at, _) in first {
        click(ann, "ender_eye", *at, BlockFace::Up).await;
    }
    seen(ann, 500).await;
    // The last eye opens the portal; its events are the caller's to read.
    click(ann, "ender_eye", *last, BlockFace::Up).await;
}

#[tokio::test]
async fn global_sound_events_carries_an_opening_end_portal_to_everyone() {
    assert_eq!(open_portal(true).await, (Some(true), Some(true)));
}

#[tokio::test]
async fn without_global_sound_events_only_those_near_hear_it() {
    assert_eq!(open_portal(false).await, (Some(false), None));
}
