//! A plugin gives a spectator the view through an entity, and takes it away
//! (`host:clients/manage`).

use crate::common::scene;
use std::time::Duration;

use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::building::start_plugins;
use crate::common::clients::only;
use crate::common::rcon::Rcon;
use crate::common::worlds::{join, nothing_for, seen_until};
use crate::mobs_hurt::{config, next, spawned};
use crate::spectator::cameras;

const STAND: &str = "@e[type=armor_stand]";
const RCON: &str = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";

/// Runs `line` and checks the views that `ann` gets. A failure says what the command
/// answered and what `ann` saw.
async fn views(admin: &mut Rcon, ann: &mut TestClient, line: &str, wanted: &[i32]) {
    let answer = admin.run(line).await;
    let got = seen_until(ann, |_, got| cameras(got).len() >= wanted.len()).await;
    assert_eq!(
        cameras(&got),
        wanted,
        "`{line}` answered `{answer}`: {got:?}"
    );
    nothing_for(ann, 600, |s| matches!(s, Seen::Camera(_))).await;
}

#[tokio::test]
async fn a_spectator_views_through_the_entity_that_a_plugin_names() {
    let settings = format!("{}{RCON}", config(None));
    // Held to the end: the instance reloads without its plugins when the folder goes.
    let dir = scene::add(only("test:commands"));
    let instance = start_plugins(&dir, &settings).await;
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());
    let (mut ann, info) = join(&instance, "Ann").await;
    let own = info.entity_id;
    let wait = Duration::from_secs(30);
    assert!(ann.wait_for_chunks(25, wait).await.unwrap());
    scene::summon(&instance, "armor_stand", [2.5, 63.0, 0.5], "");
    let got = next(&mut ann, |s| !spawned(s, "armor_stand").is_empty()).await;
    let stand = spawned(&got, "armor_stand")[0];

    // A player in survival keeps its own view.
    let view = format!("view Ann {STAND}");
    views(&mut admin, &mut ann, &view, &[]).await;

    // The mode and the view of one tick apply in that order.
    let watch = format!("watch Ann {STAND}");
    views(&mut admin, &mut ann, &watch, &[stand]).await;
    views(&mut admin, &mut ann, "unview Ann", &[own]).await;
    views(&mut admin, &mut ann, "unview Ann", &[]).await;

    // Its own UUID gives the view back too.
    views(&mut admin, &mut ann, &view, &[stand]).await;
    views(&mut admin, &mut ann, "view Ann Ann", &[own]).await;
    instance.shutdown().await;
}
