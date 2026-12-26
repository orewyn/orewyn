//! A plugin hears who gets on and off a boat and each move of it, and refuses one
//! (issue #1568).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::instance::replay::run;
use orewyn::kernel::replay::read;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common::building::{HOTBAR, item};
use crate::common::clients::SCOPES;
use crate::common::plugins;
use crate::common::worlds::{TWO_WORLDS, join, others_until, seen};
use crate::minecarts::spawned;

/// Reads until a message holds `part`, and returns all that was seen.
async fn heard(ann: &mut TestClient, part: &str) -> Vec<Seen> {
    let mut got = Vec::new();
    loop {
        let Some(next) = ann.next_seen(Duration::from_secs(10)).await.unwrap() else {
            panic!("no `{part}`: {:?}", messages(&got));
        };
        let found = matches!(&next, Seen::Message(m) if m.contains(part));
        got.push(next);
        if found {
            return got;
        }
    }
}

fn messages(got: &[Seen]) -> Vec<&str> {
    got.iter()
        .filter_map(|s| match s {
            Seen::Message(m) => Some(m.as_str()),
            _ => None,
        })
        .collect()
}

async fn use_boat(ann: &mut TestClient, boat: i32) {
    ann.use_entity(boat, InteractionHand::MainHand)
        .await
        .unwrap();
    heard(ann, "mounted minecraft:oak_boat steering true").await;
}

/// The places that the client was told its vehicle is at.
async fn put_back(ann: &mut TestClient) -> (f64, f64, f64) {
    let got = others_until(ann, |got| {
        got.iter().any(|o| matches!(o, Other::VehicleMoved(_)))
    })
    .await;
    let back = got.iter().find_map(|o| match o {
        Other::VehicleMoved(p) => Some(*p),
        _ => None,
    });
    back.unwrap()
}

/// A boat on a stone floor in front of Ann, with its entity ID and place.
async fn set_boat(instance: &Instance, ann: &mut TestClient) -> (i32, (f64, f64, f64)) {
    instance.command("gamemode creative Ann");
    instance.command("fill 0 63 -2 14 63 2 stone");
    ann.set_creative_slot(HOTBAR, item("oak_boat"))
        .await
        .unwrap();
    ann.use_item(InteractionHand::MainHand, (-90.0, 45.0), 1)
        .await
        .unwrap();
    // The other player appears too: the boat is what stands away from the spawn point.
    let away = |(_, at): &(i32, (f64, f64, f64))| at.0 > 1.0;
    let got = others_until(ann, |got| spawned(got).iter().any(away)).await;
    spawned(&got).into_iter().find(away).unwrap()
}

async fn moves(ann: &mut TestClient, bob: &mut TestClient, boat: i32, at: (f64, f64, f64)) {
    let x = |by: f64| (at.0 + by, at.1, at.2);
    ann.move_vehicle(x(1.0), -90.0).await.unwrap();
    let got = heard(ann, "timed true").await;
    let text = format!(
        "riding minecraft:oak_boat steering true from {:.1} to {:.1} yaw -90",
        at.0,
        at.0 + 1.0
    );
    assert!(
        messages(&got).iter().any(|m| m.starts_with(&text)),
        "{got:?}"
    );
    others_until(bob, |got| {
        got.iter()
            .any(|o| matches!(o, Other::Moved { id, .. } if *id == boat))
    })
    .await;
    seen(bob, 300).await;

    // Refused: Ann's client is put back and Bob never hears of the place.
    ann.move_vehicle((8.0, at.1, at.2), -90.0).await.unwrap();
    let back = put_back(ann).await;
    assert!((back.0 - at.0 - 1.0).abs() < 0.01, "{back:?}");
    let got = bob.others_for(Duration::from_millis(500)).await.unwrap();
    assert!(
        !got.iter()
            .any(|o| matches!(o, Other::Moved { id, .. } if *id == boat)),
        "{got:?}"
    );
    // A move that was on its way still counts for nothing.
    ann.move_vehicle(x(1.5), -90.0).await.unwrap();
    let got = seen(ann, 500).await;
    assert!(messages(&got).is_empty(), "{got:?}");
    // The client answers from where it was put, as vanilla's does, and moves again.
    ann.move_vehicle(back, -90.0).await.unwrap();
    heard(ann, "timed true").await;
    ann.move_vehicle(x(1.5), -90.0).await.unwrap();
    heard(ann, &format!("to {:.1}", at.0 + 1.5)).await;
}

#[tokio::test]
async fn a_plugin_hears_of_rides_and_refuses_a_move_of_a_boat() {
    for (at, scope) in SCOPES.into_iter().enumerate() {
        let dir = plugins::package_of("orewyn_test_rides");
        let dir = if scope.is_empty() {
            dir
        } else {
            dir.set("test:rides", scope)
        };
        let path = std::env::temp_dir().join(format!(
            "orewyn-test-{}-rides-{at}.orewynrpl",
            std::process::id()
        ));
        let worlds = TWO_WORLDS.replace(
            "spawn = [0.5, 64.0, 0.5]\n",
            "spawn = [0.5, 64.0, 0.5]\nphysics = \"vanilla:physics\"\n",
        );
        let extra = format!(
            "{worlds}\n[replay]\nrecord = true\nfull-outputs = true\npath = {:?}\n",
            path.display().to_string()
        );
        let instance = plugins::start(&dir, &extra).await;
        let (mut bob, _) = join(&instance, "Bob").await;
        let (mut ann, _) = join(&instance, "Ann").await;
        heard(&mut ann, "riding nothing").await;
        let (boat, place) = set_boat(&instance, &mut ann).await;

        use_boat(&mut ann, boat).await;
        moves(&mut ann, &mut bob, boat, place).await;

        ann.sneak(true).await.unwrap();
        heard(&mut ann, "dismounted Sneak").await;
        ann.sneak(false).await.unwrap();
        use_boat(&mut ann, boat).await;
        instance.command("tp Ann 2.0 64 -1.0");
        heard(&mut ann, "dismounted Teleport").await;
        seen(&mut ann, 300).await;
        use_boat(&mut ann, boat).await;
        // A rider cannot break its own boat: Bob does.
        instance.command("gamemode creative Bob");
        instance.command("tp Bob 2.0 64 -1.0");
        seen(&mut bob, 300).await;
        bob.attack(boat).await.unwrap();
        heard(&mut ann, "dismounted VehicleGone").await;
        instance.shutdown().await;

        let file = read(&std::fs::read(&path).unwrap()).unwrap();
        let outcome = run(&plugins::config(&dir, &extra), &file, Vec::new(), false).unwrap();
        assert_eq!(outcome.divergence, None, "{scope}");
        let _ = std::fs::remove_file(path);
    }
}
