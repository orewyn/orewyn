//! Magma, campfires, berry bushes, falling stalactites and stalagmites hurt a player, and
//! fire and air stay with it between visits (issues #631 and #759).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use orewyn::tools::testclient::{Fought, TestClient};

use crate::common::building::{joined, start, world};
use crate::environment::{hurt, in_block, stand_at, standing, teleported, watch};

/// Whether nothing took health in a second.
async fn unhurt(client: &mut TestClient) -> bool {
    let got = watch(client, 1000).await;
    !got.iter().any(|f| matches!(f, Fought::Health(_)))
}

#[tokio::test]
async fn magma_burns_the_feet_of_a_player_who_does_not_sneak() {
    let (instance, mut ann) = standing("survival").await;
    instance.command("setblock 0 62 0 magma_block");
    ann.sneak(true).await.unwrap();
    stand_at(&mut ann, 63.0, true).await;
    assert!(unhurt(&mut ann).await);
    ann.sneak(false).await.unwrap();
    assert_eq!(hurt(&mut ann, 2).await, [19.0, 18.0]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_lit_campfire_burns_and_a_soul_campfire_twice_as_much() {
    let lit = in_block("setblock 0 63 0 campfire", 2).await;
    assert_eq!(lit, [19.0, 18.0]);
    let soul = in_block("setblock 0 63 0 soul_campfire", 1).await;
    assert_eq!(soul, [18.0]);
}

#[tokio::test]
async fn an_unlit_campfire_is_harmless() {
    let (instance, mut ann) = standing("survival").await;
    instance.command("setblock 0 63 0 campfire[lit=false]");
    assert!(unhurt(&mut ann).await);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_berry_bush_scratches_only_who_moves_in_it() {
    let (instance, mut ann) = standing("survival").await;
    instance.command("setblock 0 62 0 grass_block");
    instance.command("setblock 0 63 0 sweet_berry_bush[age=3]");
    assert!(unhurt(&mut ann).await);
    ann.move_to(0.6, 63.0, 0.5).await.unwrap();
    assert_eq!(hurt(&mut ann, 1).await, [19.0]);
    instance.shutdown().await;
}

/// What a stalactite of `length` blocks, whose tip is two blocks above the floor, takes.
async fn stalactite(length: i32) -> Vec<f32> {
    let (instance, mut ann) = standing("survival").await;
    let ceiling = 65 + length;
    instance.command(&format!("setblock 0 {ceiling} 0 stone"));
    for y in (65..ceiling).rev() {
        let thickness = if y == 65 { "tip" } else { "frustum" };
        instance.command(&format!(
            "setblock 0 {y} 0 pointed_dripstone[vertical_direction=down,thickness={thickness}]"
        ));
    }
    instance.command(&format!("setblock 0 {ceiling} 0 air"));
    let health = hurt(&mut ann, 1).await;
    instance.shutdown().await;
    health
}

#[tokio::test]
async fn a_falling_stalactite_hurts_with_its_tip() {
    assert_eq!(stalactite(1).await, [14.0]);
    // Longer than six blocks, it hurts by its length.
    assert_eq!(stalactite(8).await, [12.0]);
}

#[tokio::test]
async fn water_breathing_keeps_a_player_from_drowning() {
    let (instance, mut ann) = standing("survival").await;
    instance.command("effect give Ann water_breathing 60");
    watch(&mut ann, 200).await;
    instance.command("fill -2 63 -2 2 64 2 water");
    let got = watch(&mut ann, 1500).await;
    assert!(
        !got.iter()
            .any(|f| matches!(f, Fought::Air(_) | Fought::Health(_))),
        "{got:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_who_rejoins_still_lacks_the_air_it_lost() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 0.5, Some(dir.path()));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("fill -2 63 -2 2 64 2 water");
    let mut air = 300;
    for _ in 0..100 {
        for seen in watch(&mut ann, 100).await {
            if let Fought::Air(a) = seen {
                air = a;
            }
        }
        if air < 150 {
            break;
        }
    }
    assert!(air < 150, "{air}");
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let got = watch(&mut ann, 500).await;
    let back = got.iter().find_map(|f| match f {
        Fought::Air(a) => Some(*a),
        _ => None,
    });
    assert!(back.is_some_and(|a| a < 200), "{got:?}");
    instance.shutdown().await;
}

/// Drops Ann from `blocks` above the tip that `block` stands on the floor.
async fn dropped_on(block: &str, blocks: f64) -> Vec<Fought> {
    let (instance, mut ann) = standing("survival").await;
    // The top of a tip is 11 sixteenths above the floor.
    let tip = 63.6875;
    teleported(&instance, &mut ann, tip + blocks).await;
    instance.command(&format!("setblock 0 63 0 {block}"));
    stand_at(&mut ann, tip + 1.0, false).await;
    watch(&mut ann, 100).await;
    stand_at(&mut ann, tip, true).await;
    let got = watch(&mut ann, 1000).await;
    instance.shutdown().await;
    got
}

#[tokio::test]
async fn a_stalagmite_adds_to_the_fall_and_doubles_the_damage() {
    for block in ["pointed_dripstone", "sulfur_spike"] {
        let got = dropped_on(
            &format!("{block}[vertical_direction=up,thickness=tip]"),
            5.0,
        )
        .await;
        // (5 + 2.5 - 3) * 2; the same fall takes 2 on plain ground.
        assert!(got.contains(&Fought::Health(11.0)), "{block}: {got:?}");
    }
}

#[tokio::test]
async fn only_an_upward_tip_is_a_stalagmite() {
    let got = dropped_on(
        "pointed_dripstone[vertical_direction=down,thickness=tip]",
        5.0,
    )
    .await;
    assert!(got.contains(&Fought::Health(18.0)), "{got:?}");
}

#[tokio::test]
async fn a_stalagmite_has_its_own_death_message() {
    let got = dropped_on(
        "pointed_dripstone[vertical_direction=up,thickness=tip]",
        20.0,
    )
    .await;
    let died = got
        .iter()
        .any(|f| matches!(f, Fought::Died(m) if m == "death.attack.stalagmite(Ann)"));
    assert!(died, "{got:?}");
}
