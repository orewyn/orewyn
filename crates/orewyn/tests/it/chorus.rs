//! An eaten chorus fruit moves the player (issue #3142).

use orewyn::tools::testclient::protocol::generated::types::{InteractionHand};
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use common::building::{joined, start, world};
use common::worlds::seen;

/// Eats the held item for long enough and returns what the client saw.
async fn eat(client: &mut TestClient, sequence: i32) -> Vec<Seen> {
    client
        .use_item(InteractionHand::MainHand, (0.0, 0.0), sequence)
        .await
        .unwrap();
    // Eating takes 32 ticks.
    seen(client, 2_500).await
}

fn teleport(got: &[Seen]) -> Option<(f64, f64, f64)> {
    got.iter().find_map(|s| match s {
        Seen::Teleport { position, .. } => Some(*position),
        _ => None,
    })
}

#[tokio::test]
async fn a_chorus_fruit_moves_the_player_with_a_sound_and_a_cooldown() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann chorus_fruit 2");
    seen(&mut ann, 500).await;

    let got = eat(&mut ann, 1).await;
    let (x, y, z) = teleport(&got).unwrap_or_else(|| panic!("no teleport: {got:?}"));
    // Within 8 blocks of where it stood, and down on the stone whose top is at 63.
    assert!((x - 0.5).abs() <= 8.0 && (z - 0.5).abs() <= 8.0, "{got:?}");
    assert!((63.0..64.0).contains(&y), "{got:?}");
    assert!((x, z) != (0.5, 0.5), "{got:?}");
    let heard = got.iter().any(|s| {
        matches!(s, Seen::PlayedSound { name, category, at, .. }
            if name == "minecraft:item.chorus_fruit.teleport" && category == "Player"
                && (at.0 - x).abs() < 0.2 && (at.2 - z).abs() < 0.2)
    });
    assert!(heard, "{got:?}");
    assert_eq!(ann.cooldown("minecraft:chorus_fruit"), Some(20), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_chorus_fruit_cannot_be_eaten_again_for_a_second() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann chorus_fruit 2");
    seen(&mut ann, 500).await;

    ann.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    // Stop looking as soon as the first fruit has moved the player.
    let mut got = Vec::new();
    for _ in 0..50 {
        got.extend(seen(&mut ann, 100).await);
        if teleport(&got).is_some() {
            break;
        }
    }
    assert!(teleport(&got).is_some(), "{got:?}");
    // Within the cooldown: the use does not start, however long the client waits.
    let got = eat(&mut ann, 2).await;
    assert_eq!(teleport(&got), None, "{got:?}");
    // After it, the second fruit works.
    let got = eat(&mut ann, 3).await;
    assert!(teleport(&got).is_some(), "{got:?}");
    instance.shutdown().await;
}
