//! A plugin gives an end gateway without an exit its exit: it hears of what entered, and that
//! comes out there (issue #2115).

use crate::common::clock::hurry;
use crate::common::scene;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common;
use crate::end_world::gateways::teleports;
use common::building::{joined, passes, start_plugins, world};
use common::holds::given;
use common::lists::run;
use common::plugins;
use common::worlds::{message, nothing_for, others_until, seen_for_ticks, seen_until, until};

/// An instance with Ann, who hears of gateways, and a gateway without an exit at `at`. The
/// directory of the plugins must live as long as the instance.
async fn gateway(at: [i32; 3]) -> (plugins::Dir, Instance, TestClient) {
    let dir = scene::add(plugins::package_of("orewyn_test_portals"));
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    run(&mut ann, "watch").await;
    let [x, y, z] = at;
    scene::block(&instance, [x, y, z], "end_gateway");
    passes(&mut ann, at, "end_gateway").await;
    (dir, instance, ann)
}

/// Reads until Ann is told `say`, and returns what she saw.
async fn told(ann: &mut TestClient, say: &str) -> Vec<Seen> {
    let want = message(say);
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    until(ann, read, |got| got.contains(&want)).await
}

#[tokio::test]
async fn a_player_waits_for_the_exit_that_a_plugin_sets_and_the_gateway_keeps_it() {
    hurry();
    let (_dir, instance, mut ann) = gateway([3, 63, 0]).await;
    ann.move_to(3.5, 63.0, 0.5).await.unwrap();
    let got = told(&mut ann, "a player in a gateway").await;
    assert!(teleports(&got).is_empty(), "{got:?}");
    ann.command("open").await.unwrap();
    // The plugin answers on its own time, which the fast clock does not shorten.
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(&mut ann, read, |got| !teleports(got).is_empty()).await;
    assert_eq!(teleports(&got), [(20.5, 63.0, 20.5)], "{got:?}");

    // The exit is saved with the gateway, so the next visit asks nobody. A gateway takes
    // nobody for the 40 ticks of its cooldown.
    seen_for_ticks(&instance, &mut ann, 40).await;
    instance.command("tp Ann 3.5 63 0.5");
    let got = seen_until(&mut ann, |_, got| teleports(got).len() >= 2).await;
    // The command moves Ann into the gateway, which takes her on at once.
    assert_eq!(
        teleports(&got),
        [(3.5, 63.0, 0.5), (20.5, 63.0, 20.5)],
        "{got:?}"
    );
    assert!(!got.contains(&message("a player in a gateway")), "{got:?}");
    let more = |s: &Seen| {
        !teleports(std::slice::from_ref(s)).is_empty() || *s == message("a player in a gateway")
    };
    nothing_for(&mut ann, 1500, more).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_who_walked_far_away_still_goes_through() {
    let (_dir, instance, mut ann) = gateway([3, 63, 0]).await;
    ann.move_to(3.5, 63.0, 0.5).await.unwrap();
    told(&mut ann, "a player in a gateway").await;
    // Beyond the view distance, so only the wait keeps the gateway loaded.
    scene::teleport(&instance, "Ann", [500.5, 63.0, 500.5]);
    seen_until(&mut ann, |_, got| !teleports(got).is_empty()).await;
    // Time in which the gateway would leave memory, were it not waited for.
    seen_for_ticks(&instance, &mut ann, 40).await;
    instance.command("open");
    let got = seen_until(&mut ann, |_, got| !teleports(got).is_empty()).await;
    assert_eq!(teleports(&got), [(20.5, 63.0, 20.5)], "{got:?}");
    nothing_for(&mut ann, 3000, |s| matches!(s, Seen::Teleport { .. })).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_entity_waits_for_the_exit_that_a_plugin_sets() {
    let (_dir, instance, mut ann) = gateway([3, 63, 0]).await;
    scene::summon(&instance, "armor_stand", [3.5, 63.0, 0.5], "");
    told(&mut ann, "armor_stand in a gateway").await;
    // From the console, so that nothing reads the move before the test does.
    instance.command("open");
    let there = |got: &[Other]| {
        got.iter().any(|o| {
            matches!(o, Other::Moved { position: (x, _, z), .. }
                if (x - 20.5).abs() < 0.01 && (z - 20.5).abs() < 0.01)
        })
    };
    let got = others_until(&mut ann, there).await;
    assert!(there(&got), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_ender_pearl_waits_for_the_exit_that_a_plugin_sets() {
    hurry();
    let (_dir, instance, mut ann) = gateway([0, 64, -3]).await;
    given(&instance, &mut ann, "Ann", "ender_pearl").await;
    // North, into the gateway at the height of her eyes.
    ann.use_item(InteractionHand::MainHand, (180.0, 0.0), 1)
        .await
        .unwrap();
    let got = told(&mut ann, "a pearl in a gateway").await;
    assert!(teleports(&got).is_empty(), "{got:?}");
    ann.command("open").await.unwrap();
    let got = seen_until(&mut ann, |_, got| !teleports(got).is_empty()).await;
    let to = teleports(&got);
    let [(x, _, z)] = to[..] else {
        panic!("one landing: {got:?}");
    };
    assert!((x - 20.5).abs() < 0.01 && (z - 20.5).abs() < 0.01, "{to:?}");
    nothing_for(&mut ann, 3000, |s| matches!(s, Seen::Teleport { .. })).await;
    instance.shutdown().await;
}
