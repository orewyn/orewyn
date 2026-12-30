//! Items used over time: what a second player hears and sees of goat horns and spyglasses
//! (issue #1336), and sees of every other use (issue #2154).

use std::time::Instant;

use orewyn::instance::Instance;
use orewyn::protocol::IdOr;
use orewyn::protocol::generated::types::{DataComponent, EntityDataValue, InteractionHand};
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use common::building::{HOTBAR, handled, item, joined, seen_until_ack, start, until_holds, world};
use common::movement::PATIENCE;
use common::worlds::{nothing_for, seen};

/// `sing_goat_horn` in the `instrument` registry that clients are sent.
const SING: i32 = 6;

/// Ann holding `held`, if it names an item, and Bob six blocks to the east.
async fn pair(held: Option<&str>) -> (Instance, TestClient, TestClient) {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(6.5, 63.0, 0.5).await.unwrap();
    handled(&mut bob, 1).await;
    if let Some(held) = held {
        instance.command(&format!("give Ann {held}"));
        until_holds(&mut ann, HOTBAR, held).await;
    }
    (instance, ann, bob)
}

/// What the client sees until `done` holds for it and for what the client shows then.
async fn read_until(
    client: &mut TestClient,
    done: impl Fn(&TestClient, &[Seen]) -> bool,
) -> Vec<Seen> {
    let deadline = Instant::now() + PATIENCE;
    let mut got = Vec::new();
    while !done(client, &got) && Instant::now() < deadline {
        got.extend(seen(client, 100).await);
    }
    got
}

/// Waits until the other player shows these hand flags.
async fn shows(client: &mut TestClient, flags: i8, what: &str) {
    read_until(client, |c, _| hand_flags(c) == Some(flags)).await;
    assert_eq!(hand_flags(client), Some(flags), "{what}");
}

fn entity_sound(s: &Seen) -> bool {
    matches!(s, Seen::EntitySound { .. })
}

fn played_sound(s: &Seen) -> bool {
    matches!(s, Seen::PlayedSound { .. })
}

fn teleport(s: &Seen) -> bool {
    matches!(s, Seen::Teleport { .. })
}

async fn use_in(client: &mut TestClient, hand: InteractionHand, sequence: i32) {
    client.use_item(hand, (0.0, 0.0), sequence).await.unwrap();
}

/// The sounds by name that follow an entity, with their volume and volume slider.
fn heard(got: &[Seen]) -> Vec<(&str, &str, f32)> {
    got.iter()
        .filter_map(|s| match s {
            Seen::EntitySound {
                name,
                category,
                volume,
                ..
            } => Some((name.as_str(), category.as_str(), *volume)),
            _ => None,
        })
        .collect()
}

/// The sounds by name that stay where they were made, as [`heard`].
fn heard_there(got: &[Seen]) -> Vec<(&str, &str, f32)> {
    got.iter()
        .filter_map(|s| match s {
            Seen::PlayedSound {
                name,
                category,
                volume,
                ..
            } => Some((name.as_str(), category.as_str(), *volume)),
            _ => None,
        })
        .collect()
}

/// The hand flags of the only entity that `client` shows.
fn hand_flags(client: &TestClient) -> Option<i8> {
    let other = client.entities().next()?;
    match other.metadata.get(&8)? {
        EntityDataValue::Byte { value } => Some(*value),
        _ => None,
    }
}

#[tokio::test]
async fn others_hear_a_goat_horn_of_its_kind_once_per_cooldown() {
    let (instance, mut ann, mut bob) = pair(None).await;
    // Not the default horn, as a creative client makes it.
    let instrument = DataComponent::Instrument {
        value: IdOr::Id(SING),
    };
    ann.set_creative_stack(HOTBAR, item("goat_horn"), 1, vec![instrument])
        .await
        .unwrap();
    use_in(&mut ann, InteractionHand::MainHand, 1).await;
    let cooling = |c: &TestClient| c.cooldown("minecraft:goat_horn");
    let own = read_until(&mut ann, |c, _| cooling(c) == Some(140)).await;
    assert_eq!(cooling(&ann), Some(140), "{own:?}");
    // Its own client plays the horn itself.
    assert_eq!(heard(&own), [], "{own:?}");
    let got = read_until(&mut bob, |c, got| {
        !heard(got).is_empty() && hand_flags(c) == Some(1)
    })
    .await;
    let sing = ("minecraft:item.goat_horn.sound.1", "Record", 16.0);
    assert_eq!(heard(&got), [sing], "{got:?}");
    assert_eq!(hand_flags(&bob), Some(1));
    nothing_for(&mut bob, 300, entity_sound).await;
    nothing_for(&mut ann, 500, entity_sound).await;

    ann.release_use_item(2).await.unwrap();
    shows(&mut bob, 0, "let go").await;
    use_in(&mut ann, InteractionHand::MainHand, 3).await;
    seen_until_ack(&mut ann, 3).await;
    nothing_for(&mut bob, 300, entity_sound).await;
    assert_eq!(hand_flags(&bob), Some(0));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_goat_horn_is_heard_up_to_its_range() {
    let (instance, mut ann, mut bob) = pair(Some("goat_horn")).await;
    instance.command("tp Bob 200.5 63 0.5");
    let moved = read_until(&mut bob, |_, got| got.iter().any(teleport)).await;
    assert!(moved.iter().any(teleport), "{moved:?}");
    use_in(&mut ann, InteractionHand::MainHand, 1).await;
    let near = read_until(&mut bob, |_, got| !heard(got).is_empty()).await;
    let ponder = ("minecraft:item.goat_horn.sound.0", "Record", 16.0);
    assert_eq!(heard(&near), [ponder], "{near:?}");
    nothing_for(&mut bob, 300, entity_sound).await;

    instance.command("tp Bob 300.5 63 0.5");
    let moved = read_until(&mut bob, |_, got| got.iter().any(teleport)).await;
    assert!(moved.iter().any(teleport), "{moved:?}");
    seen(&mut ann, 7_000).await;
    seen(&mut bob, 100).await;
    use_in(&mut ann, InteractionHand::MainHand, 2).await;
    seen_until_ack(&mut ann, 2).await;
    nothing_for(&mut bob, 300, entity_sound).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn others_see_and_hear_a_spyglass_until_it_is_put_away() {
    let (instance, mut ann, mut bob) = pair(Some("spyglass")).await;
    use_in(&mut ann, InteractionHand::MainHand, 1).await;
    let got = read_until(&mut bob, |c, got| {
        !heard_there(got).is_empty() && hand_flags(c) == Some(1)
    })
    .await;
    let used = ("minecraft:item.spyglass.use", "Player", 1.0);
    assert_eq!(heard_there(&got), [used], "{got:?}");
    assert_eq!(hand_flags(&bob), Some(1));
    nothing_for(&mut bob, 300, played_sound).await;

    ann.release_use_item(2).await.unwrap();
    let let_go = read_until(&mut bob, |c, got| {
        !heard_there(got).is_empty() && hand_flags(c) == Some(0)
    })
    .await;
    let stopped = ("minecraft:item.spyglass.stop_using", "Player", 1.0);
    assert_eq!(heard_there(&let_go), [stopped], "{let_go:?}");
    assert_eq!(hand_flags(&bob), Some(0));
    nothing_for(&mut bob, 300, played_sound).await;

    // A switch to another slot ends the use too.
    use_in(&mut ann, InteractionHand::MainHand, 3).await;
    shows(&mut bob, 1, "used again").await;
    ann.select_slot(1).await.unwrap();
    shows(&mut bob, 0, "put away").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn others_see_a_player_eat_drink_draw_and_block() {
    let (instance, mut ann, mut bob) = pair(None).await;
    let uses = ["golden_apple", "potion", "bow", "trident", "shield"];
    for (sequence, name) in (1..).step_by(2).zip(uses) {
        instance.command("clear Ann");
        instance.command(&format!("give Ann {name}"));
        until_holds(&mut ann, HOTBAR, name).await;
        use_in(&mut ann, InteractionHand::MainHand, sequence).await;
        shows(&mut bob, 1, name).await;
        ann.release_use_item(sequence + 1).await.unwrap();
        shows(&mut bob, 0, name).await;
    }

    // The other hand says so.
    ann.swap_hands().await.unwrap();
    use_in(&mut ann, InteractionHand::OffHand, 21).await;
    shows(&mut bob, 3, "off hand").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_meal_that_is_over_is_no_longer_shown() {
    let (instance, mut ann, mut bob) = pair(Some("golden_apple")).await;
    use_in(&mut ann, InteractionHand::MainHand, 1).await;
    shows(&mut bob, 1, "eating").await;
    shows(&mut bob, 0, "eaten").await;
    instance.shutdown().await;
}
