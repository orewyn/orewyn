//! A velocity that a plugin gives a player.

use std::time::Duration;

use orewyn::tools::testclient::{Fought, Seen, TestClient};

use super::start;
use crate::common::answers::{seen_until, up_to_now};
use crate::common::clock;
use crate::common::movement::teleport;
use crate::common::worlds::{fought_until, nothing_for};

#[tokio::test]
async fn a_launch_is_heard_as_a_push_before_the_next_move() {
    let (instance, _dir, mut ann) = start().await;
    // What the plugin says of pushes and moves, up to the first of them and what came with it.
    let said = async |ann: &mut TestClient| -> Vec<String> {
        let heard = |s: &Seen| match s {
            Seen::Message(m) if m.starts_with("push ") || m == "move" => Some(m.clone()),
            _ => None,
        };
        let got = seen_until(ann, |got| got.iter().any(|s| heard(s).is_some())).await;
        let rest = up_to_now(&instance, ann).await;
        got.iter().chain(&rest).filter_map(heard).collect()
    };

    ann.command("body launch").await.unwrap();
    assert_eq!(said(&mut ann).await, ["push set 0.50 1.50 0.00"]);
    ann.move_to(0.95, 65.5, 0.5).await.unwrap();
    assert_eq!(said(&mut ann).await, ["move"]);
}

#[tokio::test]
async fn a_launch_is_not_set_back() {
    let (_instance, _dir, mut ann) = start().await;

    ann.command("body launch").await.unwrap();
    let pushed = |f: &Fought| {
        matches!(f, Fought::Velocity { velocity: (x, y, _), .. }
            if (x - 0.5).abs() < 0.01 && (y - 1.5).abs() < 0.01)
    };
    let fought = fought_until(&mut ann, |got| got.iter().any(pushed)).await;
    assert!(fought.iter().any(pushed), "{fought:?}");

    // The arc that the client flies with that velocity.
    let (mut at, mut up) = ([0.5, 64.0, 0.5], 1.5);
    let mut path = Vec::new();
    for _ in 0..8 {
        at = [at[0] + 0.45, at[1] + up, at[2]];
        up = (up - 0.08) * 0.98;
        path.push(at);
    }
    for [x, y, z] in path {
        ann.move_to(x, y, z).await.unwrap();
        clock::sleep(Duration::from_millis(60)).await;
    }
    // What the walk brought is read here too.
    nothing_for(&mut ann, 500, teleport).await;
}
