//! The box that an attack finds follows the pose of the target (issue #2510).

use std::time::Duration;

use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;

use super::{Duel, duel_on, fought, health};
use crate::common::beds::SLEEPING;
use crate::common::building::{start, world};
use crate::common::worlds::seen;

const SWIMMING: u8 = 3;

/// A duel in a world with vanilla's physics and beds, on the floor at y = 63.
async fn survival_duel() -> Duel {
    let config = world("survival", 0.5, None) + "physics = \"vanilla:physics\"\n";
    duel_on(start(&config, "stone").await, 63.0).await
}

/// Waits until Ann sees Bob take `pose`.
async fn sees_pose(d: &mut Duel, pose: u8) {
    let got = d.ann.others_for(Duration::from_millis(500)).await.unwrap();
    let posed = |o: &Other| matches!(o, Other::Posed { pose: p, .. } if *p == pose);
    assert!(got.iter().any(posed), "{got:?}");
}

/// Ann, standing at `x` and `z`, hits Bob. What Bob's health says.
async fn hit_from(mut d: Duel, x: f64, z: f64) -> Vec<f32> {
    // A command, since physics refuses a step this long.
    d.instance.command(&format!("tp Ann {x} 63 {z}"));
    d.ann.others_for(Duration::from_millis(300)).await.unwrap();
    fought(&mut d.bob).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    let left = health(&fought(&mut d.bob).await);
    d.instance.shutdown().await;
    left
}

#[tokio::test]
async fn a_hit_passes_over_a_swimming_player() {
    let mut d = survival_duel().await;
    d.instance.command("setblock 2 63 0 water");
    d.bob.sprint(true).await.unwrap();
    sees_pose(&mut d, SWIMMING).await;
    // 5.95 from the eyes to a standing box, 6.04 to a swimming one; the reach is 6.
    assert_eq!(hit_from(d, 8.25, 0.5).await, Vec::<f32>::new());
}

#[tokio::test]
async fn a_hit_passes_over_a_sleeping_player() {
    let mut d = survival_duel().await;
    d.instance
        .command("setblock 2 63 1 red_bed[facing=south,part=foot]");
    d.instance
        .command("setblock 2 63 2 red_bed[facing=south,part=head]");
    d.instance.command("time set night");
    seen(&mut d.bob, 300).await;
    d.bob
        .use_item_on([2, 63, 2], BlockFace::Up, 1)
        .await
        .unwrap();
    sees_pose(&mut d, SLEEPING).await;
    // 5.9 from the eyes to a standing box, 6.1 to a sleeping one.
    assert_eq!(hit_from(d, 8.7, 2.5).await, Vec::<f32>::new());
}
