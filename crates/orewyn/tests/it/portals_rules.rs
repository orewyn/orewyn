//! The game rules of Nether portals (milestone 0.5.2): they decide when plugins hear of a
//! travel.

use crate::common;
use crate::common::scene;

use common::answers::command_seen;
use common::building::joined;
use common::clients::only;
use common::plugins;
use common::portals::{build_frame, light, start, worlds};
use common::worlds::{message, seen_for_ticks, seen_until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

/// Where the client stands in the portal of `build_frame`.
const STAND: (f64, f64, f64) = (2.0, 64.0, 3.5);

/// Ann in creative mode at a lit portal, and a plugin that says where it would lead.
async fn watched() -> (Instance, TestClient, tempfile::TempDir, plugins::Dir) {
    let dir = tempfile::tempdir().unwrap();
    let plugin = scene::add(only("test:portal-watch"));
    let config = plugins::config(&plugin, &worlds(&dir.path().join("world"), "creative"));
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    build_frame(&mut ann).await;
    light(&mut ann).await;
    (instance, ann, dir, plugin)
}

fn heard() -> Seen {
    message("Nether portal would lead to orewyn:nether")
}

#[tokio::test]
async fn the_portal_rules_decide_who_travels_and_when() {
    let (instance, mut ann, _dir, _plugin) = watched().await;
    let off = "gamerule allow_entering_nether_using_portals false";
    command_seen(&instance, &mut ann, off).await;
    ann.move_to(STAND.0, STAND.1, STAND.2).await.unwrap();
    let got = seen_for_ticks(&instance, &mut ann, 30).await;
    assert!(!got.contains(&heard()), "{got:?}");
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    seen_for_ticks(&instance, &mut ann, 30).await;

    instance.command("gamerule allow_entering_nether_using_portals true");
    let long = "gamerule players_nether_portal_creative_delay 100000";
    command_seen(&instance, &mut ann, long).await;
    ann.move_to(STAND.0, STAND.1, STAND.2).await.unwrap();
    let got = seen_for_ticks(&instance, &mut ann, 30).await;
    assert!(!got.contains(&heard()), "{got:?}");
    instance.command("gamerule players_nether_portal_creative_delay 0");
    seen_until(&mut ann, |_, got| got.contains(&heard())).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn the_default_delay_holds_a_survival_player() {
    let (instance, mut ann, _dir, _plugin) = watched().await;
    instance.command("gamerule players_nether_portal_default_delay 100000");
    command_seen(&instance, &mut ann, "gamemode survival Ann").await;
    ann.move_to(STAND.0, STAND.1, STAND.2).await.unwrap();
    // Longer than the four seconds of vanilla's default.
    let got = seen_for_ticks(&instance, &mut ann, 120).await;
    assert!(!got.contains(&heard()), "{got:?}");
    instance.command("gamerule players_nether_portal_default_delay 0");
    seen_until(&mut ann, |_, got| got.contains(&heard())).await;
    instance.shutdown().await;
}
