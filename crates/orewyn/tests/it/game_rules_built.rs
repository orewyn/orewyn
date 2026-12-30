//! The game rules `limited_crafting`, `max_command_forks` and `global_sound_events`, as a
//! client sees them (issue #1070).

use crate::common::recipes;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, ContainerInput};
use orewyn::tools::testclient::{BookSeen, Seen, TestClient};

use crate::common;
use crate::game_rules::answers;
use crate::portals::ring;
use common::answers::{answered, seen_until, up_to_now};
use common::building::{item, joined, start, world};
use common::inventory::{Player, some};
use common::lists::Lists;
use common::portals::{click, save};
use common::worlds::{message, seen};

/// The level event of an end portal that opens.
const END_PORTAL: i32 = 1038;

/// How often the client was told that its book gained the recipe of the oak planks.
fn unlocked(ann: &Player) -> usize {
    let planks = Some((item("oak_planks"), 4));
    let gained = |b: &&BookSeen| {
        matches!(b, BookSeen::Added { recipes, .. }
            if recipes.iter().any(|r| r.result == planks))
    };
    ann.book.iter().filter(gained).count()
}

#[tokio::test]
async fn limited_crafting_makes_only_unlocked_recipes_and_tells_the_client() {
    let (_world, config) = recipes::given(&world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut client = joined(&instance, "Ann").await;
    instance.command("gamerule limited_crafting true");
    let limited = Seen::LimitedCrafting(true);
    seen_until(&mut client, |got| got.contains(&limited)).await;
    let mut ann = Player::new(client);
    instance.command("give Ann oak_log 2");
    // The log unlocks the planks, as their advancement rewards them: lock them again.
    ann.until(|p| p.own.at(36) == some("oak_log", 2) && unlocked(p) > 0)
        .await;
    instance.command("recipe take Ann *");
    ann.until(|p| p.book.iter().any(|b| matches!(b, BookSeen::Removed(_))))
        .await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.until(|p| p.own.at(1) == some("oak_log", 2)).await;
    ann.stays(400, |p| p.own.at(0).is_none()).await;
    // A click on the empty output takes nothing.
    ann.click(0, 0, 0, ContainerInput::Pickup).await;
    ann.stays(400, |p| p.own.at(1) == some("oak_log", 2)).await;

    let before = unlocked(&ann);
    instance.command("recipe give Ann oak_planks");
    ann.until(|p| unlocked(p) > before).await;
    // Any change of the grid shows what it makes now.
    ann.click(0, 1, 1, ContainerInput::Pickup).await;
    ann.until(|p| p.own.at(0) == some("oak_planks", 4)).await;

    instance.command("gamerule limited_crafting false");
    let free = Seen::LimitedCrafting(false);
    seen_until(&mut ann.client, |got| got.contains(&free)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn max_command_forks_bounds_the_sources_of_a_line() {
    let lists = Lists::new("command-forks");
    let config = format!("{}{}", lists.toml(), world("creative", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let _bob = joined(&instance, "Bob").await;
    // One source takes the step and two run the command: three in all.
    let line = "execute as @a run say x";
    let set = "max_command_forks is now set to: 2";
    assert!(answers(&instance, &mut ann, "gamerule max_command_forks 2", set).await);
    let said = answered(&mut ann, line).await;
    let refused = message("Too many command forks (maximum 2)");
    assert!(said.contains(&refused), "{said:?}");
    let set = "max_command_forks is now set to: 3";
    assert!(answers(&instance, &mut ann, "gamerule max_command_forks 3", set).await);
    let said = answered(&mut ann, line).await;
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
    let far_away = |s: &Seen| matches!(s, Seen::Teleport { position, .. } if position.0 > 499.0);
    seen_until(&mut bob, |got| got.iter().any(far_away)).await;
    open(&mut ann).await;
    let heard = |got: &[Seen]| {
        got.iter().find_map(|s| match s {
            Seen::LevelEvent(END_PORTAL, _, _, global) => Some(*global),
            _ => None,
        })
    };
    let near = seen_until(&mut ann, |got| heard(got).is_some()).await;
    // Bob is told in the same tick as Ann, so before what the console says now.
    let far = up_to_now(&instance, &mut bob).await;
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
