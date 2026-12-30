//! An eaten chorus fruit moves the player (issue #3142).

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use common::building::{joined, start, use_main_hand, world};
use common::worlds::{nothing_for, seen_until};

/// A player on stone who holds two chorus fruit.
async fn holder() -> (Instance, TestClient) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann chorus_fruit 2");
    seen_until(&mut ann, |_, got| {
        got.iter().any(|s| matches!(s, Seen::Screen(_)))
    })
    .await;
    (instance, ann)
}

fn teleport(got: &[Seen]) -> Option<(f64, f64, f64)> {
    got.iter().find_map(|s| match s {
        Seen::Teleport { position, .. } => Some(*position),
        _ => None,
    })
}

fn sound(s: &Seen) -> Option<(f64, f64, f64)> {
    match s {
        Seen::PlayedSound {
            name, category, at, ..
        } if name == "minecraft:item.chorus_fruit.teleport" && category == "Player" => Some(*at),
        _ => None,
    }
}

#[tokio::test]
async fn a_chorus_fruit_moves_the_player_with_a_sound_and_a_cooldown() {
    let (instance, mut ann) = holder().await;
    use_main_hand(&mut ann, 1).await;
    let got = seen_until(&mut ann, |c, got| {
        teleport(got).is_some()
            && got.iter().any(|s| sound(s).is_some())
            && c.cooldown("minecraft:chorus_fruit").is_some()
    })
    .await;
    let (x, y, z) = teleport(&got).unwrap();
    // Within 8 blocks of where it stood, and down on the stone whose top is at 63.
    assert!((x - 0.5).abs() <= 8.0 && (z - 0.5).abs() <= 8.0, "{got:?}");
    assert!((63.0..64.0).contains(&y), "{got:?}");
    assert!((x, z) != (0.5, 0.5), "{got:?}");
    let at = got.iter().find_map(sound).unwrap();
    assert!((at.0 - x).abs() < 0.2 && (at.2 - z).abs() < 0.2, "{got:?}");
    assert_eq!(ann.cooldown("minecraft:chorus_fruit"), Some(20), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_chorus_fruit_cannot_be_eaten_again_for_a_second() {
    let (instance, mut ann) = holder().await;
    use_main_hand(&mut ann, 1).await;
    seen_until(&mut ann, |_, got| teleport(got).is_some()).await;
    // Within the cooldown the use does not start, however long the client waits. A meal
    // takes 32 ticks.
    use_main_hand(&mut ann, 2).await;
    nothing_for(&mut ann, 2_500, |s| matches!(s, Seen::Teleport { .. })).await;
    // After it, the second fruit works.
    use_main_hand(&mut ann, 3).await;
    seen_until(&mut ann, |_, got| teleport(got).is_some()).await;
    instance.shutdown().await;
}
