//! `orewyn:player/push`: a plugin hears every velocity that the server gives a player's own
//! client, whether the client adds it or takes it instead of its own (issue #1097). A launch by
//! a plugin is in [`super::body`].

use crate::common::clock::hurry;
use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{EntityDataValue, InteractionHand};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common;
use crate::fishing::{pool_on, use_rod};
use crate::melee::duel;
use common::building::{HOTBAR, handled, joined, start_plugins, until_holds, world};
use common::clients::only;
use common::plugins::Dir;
use common::worlds::{others_until, seen, seen_until};

/// An instance with the plugin, a stone floor and a world of `mode`.
async fn started(dir: &Dir, mode: &str) -> Instance {
    common::logs::capture();
    start_plugins(dir, &world(mode, 0.5, None)).await
}

/// What the plugin says of pushes until one line starts with `start`.
async fn pushed(client: &mut TestClient, start: &str) -> Vec<String> {
    let wanted = |s: &Seen| matches!(s, Seen::Message(m) if m.starts_with(start));
    seen_until(client, |_, got| got.iter().any(wanted))
        .await
        .into_iter()
        .filter_map(|s| match s {
            Seen::Message(m) if m.starts_with("push ") => Some(m),
            _ => None,
        })
        .collect()
}

/// Ann, joined and standing on the floor.
async fn standing(instance: &Instance) -> TestClient {
    let mut ann = joined(instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    handled(&mut ann).await;
    ann
}

#[tokio::test]
async fn knockback_of_a_hit_replaces_the_velocity() {
    let mut d = duel("test:changes-see").await;
    // What the duel already said of pushes is read and left.
    seen(&mut d.bob, 500).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    let got = pushed(&mut d.bob, "push set ").await;
    assert!(got.iter().any(|l| l.starts_with("push set ")), "{got:?}");
    d.instance.shutdown().await;
}

#[tokio::test]
async fn a_wind_burst_adds_to_the_velocity() {
    hurry();
    // The directory lives as long as the instance, which reloads what changes in it.
    let dir = scene::add(only("test:changes-see"));
    let instance = started(&dir, "survival").await;
    let mut ann = standing(&instance).await;
    let mut bob = joined(&instance, "Bob").await;
    bob.move_to(1.5, 63.0, 0.5).await.unwrap();
    scene::give(&instance, "Ann", "wind_charge", 16);
    until_holds(&mut ann, HOTBAR, "wind_charge").await;
    seen(&mut bob, 500).await;
    ann.use_item(InteractionHand::MainHand, (0.0, 90.0), 1)
        .await
        .unwrap();
    let got = pushed(&mut bob, "push add ").await;
    assert!(got.iter().any(|l| l.starts_with("push add ")), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_pull_of_a_fishing_rod_adds_to_the_velocity() {
    let dir = scene::add(only("test:changes-see"));
    let instance = started(&dir, "survival").await;
    let (instance, mut ann, mut bob) = pool_on(instance).await;
    bob.move_to(4.5, 63.0, 0.5).await.unwrap();
    seen(&mut bob, 500).await;
    use_rod(&mut ann, (-90.0, 0.0), 1).await;
    // The bobber is in flight for a moment before it hangs on Bob: it then names him.
    let hooked = |o: &[Other]| {
        o.iter().any(|o| {
            matches!(o, Other::Described { values, .. }
                if values.iter().any(|(i, v)| *i == 8
                    && matches!(v, EntityDataValue::Int { value } if value.0 > 0)))
        })
    };
    let got = others_until(&mut bob, hooked).await;
    assert!(hooked(&got), "{got:?}");
    use_rod(&mut ann, (-90.0, 0.0), 2).await;
    let got = pushed(&mut bob, "push add -").await;
    // Ann stands to the west of Bob.
    assert!(got.iter().any(|l| l.starts_with("push add -")), "{got:?}");
    instance.shutdown().await;
}
