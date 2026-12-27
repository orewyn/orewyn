//! Items used over time: what a second player hears and sees of goat horns and spyglasses
//! (issue #1336), and sees of every other use (issue #2154).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::protocol::IdOr;
use orewyn::protocol::generated::types::{DataComponent, EntityDataValue, InteractionHand};
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use common::building::{HOTBAR, item, joined, start, world};
use common::worlds::seen;

/// `sing_goat_horn` in the `instrument` registry that clients are sent.
const SING: i32 = 6;

/// Ann with the item that `give` puts in her hand, if it names one, and Bob six blocks to the east.
async fn pair(give: &str) -> (Instance, TestClient, TestClient) {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(6.5, 63.0, 0.5).await.unwrap();
    instance.command(give);
    seen(&mut ann, 600).await;
    seen(&mut bob, 300).await;
    (instance, ann, bob)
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
    let (instance, mut ann, mut bob) = pair("clear Ann").await;
    // Not the default horn, as a creative client makes it.
    let instrument = DataComponent::Instrument {
        value: IdOr::Id(SING),
    };
    ann.set_creative_stack(HOTBAR, item("goat_horn"), 1, vec![instrument])
        .await
        .unwrap();
    seen(&mut ann, 600).await;
    use_in(&mut ann, InteractionHand::MainHand, 1).await;
    let own = seen(&mut ann, 500).await;
    assert_eq!(ann.cooldown("minecraft:goat_horn"), Some(140), "{own:?}");
    // Its own client plays the horn itself.
    assert_eq!(heard(&own), [], "{own:?}");
    let got = seen(&mut bob, 300).await;
    let sing = ("minecraft:item.goat_horn.sound.1", "Record", 16.0);
    assert_eq!(heard(&got), [sing], "{got:?}");
    assert_eq!(hand_flags(&bob), Some(1));

    ann.release_use_item(2).await.unwrap();
    seen(&mut ann, 200).await;
    use_in(&mut ann, InteractionHand::MainHand, 3).await;
    seen(&mut ann, 300).await;
    let again = seen(&mut bob, 300).await;
    assert_eq!(heard(&again), [], "{again:?}");
    assert_eq!(hand_flags(&bob), Some(0));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_goat_horn_is_heard_up_to_its_range() {
    let (instance, mut ann, mut bob) = pair("give Ann goat_horn").await;
    instance.command("tp Bob 200.5 63 0.5");
    seen(&mut bob, 600).await;
    use_in(&mut ann, InteractionHand::MainHand, 1).await;
    seen(&mut ann, 300).await;
    let near = seen(&mut bob, 300).await;
    let ponder = ("minecraft:item.goat_horn.sound.0", "Record", 16.0);
    assert_eq!(heard(&near), [ponder], "{near:?}");

    instance.command("tp Bob 300.5 63 0.5");
    seen(&mut bob, 600).await;
    seen(&mut ann, 7_000).await;
    seen(&mut bob, 100).await;
    use_in(&mut ann, InteractionHand::MainHand, 2).await;
    seen(&mut ann, 300).await;
    let far = seen(&mut bob, 300).await;
    assert_eq!(heard(&far), [], "{far:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn others_see_and_hear_a_spyglass_until_it_is_put_away() {
    let (instance, mut ann, mut bob) = pair("give Ann spyglass").await;
    use_in(&mut ann, InteractionHand::MainHand, 1).await;
    seen(&mut ann, 300).await;
    let got = seen(&mut bob, 300).await;
    let used = ("minecraft:item.spyglass.use", "Player", 1.0);
    assert_eq!(heard_there(&got), [used], "{got:?}");
    assert_eq!(hand_flags(&bob), Some(1));

    ann.release_use_item(2).await.unwrap();
    seen(&mut ann, 300).await;
    let let_go = seen(&mut bob, 300).await;
    let stopped = ("minecraft:item.spyglass.stop_using", "Player", 1.0);
    assert_eq!(heard_there(&let_go), [stopped], "{let_go:?}");
    assert_eq!(hand_flags(&bob), Some(0));

    // A switch to another slot ends the use too.
    use_in(&mut ann, InteractionHand::MainHand, 3).await;
    seen(&mut ann, 300).await;
    seen(&mut bob, 300).await;
    assert_eq!(hand_flags(&bob), Some(1));
    ann.select_slot(1).await.unwrap();
    seen(&mut ann, 300).await;
    seen(&mut bob, 300).await;
    assert_eq!(hand_flags(&bob), Some(0));
    instance.shutdown().await;
}

#[tokio::test]
async fn others_see_a_player_eat_drink_draw_and_block() {
    let (instance, mut ann, mut bob) = pair("clear Ann").await;
    let uses = ["golden_apple", "potion", "bow", "trident", "shield"];
    for (sequence, name) in (1..).step_by(2).zip(uses) {
        instance.command("clear Ann");
        instance.command(&format!("give Ann {name}"));
        seen(&mut ann, 300).await;
        seen(&mut bob, 100).await;
        use_in(&mut ann, InteractionHand::MainHand, sequence).await;
        seen(&mut ann, 300).await;
        seen(&mut bob, 100).await;
        assert_eq!(hand_flags(&bob), Some(1), "{name}");
        ann.release_use_item(sequence + 1).await.unwrap();
        seen(&mut ann, 300).await;
        seen(&mut bob, 100).await;
        assert_eq!(hand_flags(&bob), Some(0), "{name} let go");
    }

    // The other hand says so.
    ann.swap_hands().await.unwrap();
    seen(&mut ann, 300).await;
    use_in(&mut ann, InteractionHand::OffHand, 21).await;
    seen(&mut ann, 300).await;
    seen(&mut bob, 100).await;
    assert_eq!(hand_flags(&bob), Some(3));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_meal_that_is_over_is_no_longer_shown() {
    let (instance, mut ann, mut bob) = pair("give Ann golden_apple").await;
    use_in(&mut ann, InteractionHand::MainHand, 1).await;
    seen(&mut ann, 300).await;
    seen(&mut bob, 100).await;
    assert_eq!(hand_flags(&bob), Some(1));
    seen(&mut ann, 2_000).await;
    seen(&mut bob, 100).await;
    assert_eq!(hand_flags(&bob), Some(0));
    instance.shutdown().await;
}
