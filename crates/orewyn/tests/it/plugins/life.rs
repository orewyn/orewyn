//! `orewyn:player/death` and `respawn`: a plugin keeps a player alive, keeps what the dead
//! carry, holds them on the death screen or brings them back in another world (issue #960).

use crate::common::clock::count_ticks;
use crate::common::scene;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Fought, Seen, TestClient};

use crate::common;
use crate::drops::carried as diamonds;
use common::answers::seen_until;
use common::building::{joined, until_holds, world};
use common::clients::only;
use common::fights::no_fight_for;
use common::plugins::{self, Dir};
use common::portals;
use common::worlds::fought_until;

/// Instant damage far past full health.
const KILL: &str = "effect give Ann instant_damage 1 10";
const BACK: (f64, f64, f64) = (0.5, 63.0, 0.5);

/// Ann with five diamonds, in survival, with only `id` turned on.
async fn ann_with(id: &str) -> (Instance, TestClient, Dir) {
    let dir = scene::add(only(id));
    let config = plugins::config(&dir, &world("survival", 0.5, None));
    common::logs::capture();
    let providers = common::building::providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    let ann = with_diamonds(&instance).await;
    (instance, ann, dir)
}

async fn with_diamonds(instance: &Instance) -> TestClient {
    let mut ann = joined(instance, "Ann").await;
    scene::give(instance, "Ann", "diamond", 5);
    until_holds(&mut ann, 36, "diamond").await;
    ann
}

fn died(got: &[Fought]) -> bool {
    got.iter().any(|f| matches!(f, Fought::Died(_)))
}

fn respawned(got: &[Seen]) -> Option<(&str, (f64, f64, f64))> {
    got.iter().find_map(|s| match s {
        Seen::Respawn {
            dimension,
            position,
            ..
        } => Some((dimension.as_str(), *position)),
        _ => None,
    })
}

#[tokio::test]
async fn a_cancelled_death_leaves_the_player_alive_with_full_health() {
    let (instance, mut ann, _dir) = ann_with("test:death-stop").await;
    instance.command(KILL);
    let full = Fought::Health(20.0);
    let got = fought_until(&mut ann, |got| got.contains(&full)).await;
    assert!(got.contains(&full), "{got:?}");
    assert!(!got.contains(&Fought::Health(0.0)), "{got:?}");
    assert!(!died(&got), "{got:?}");
    let dead = |f: &Fought| matches!(f, Fought::Died(_)) || *f == Fought::Health(0.0);
    no_fight_for(&mut ann, 1_500, dead).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_keeps_the_inventory_of_the_dead() {
    let (instance, mut ann, _dir) = ann_with("test:death-keep").await;
    instance.command(KILL);
    let told = Seen::Message("died of minecraft:magic, by another: false".into());
    let got = seen_until(&mut ann, |got| got.contains(&told)).await;
    assert!(got.contains(&told), "{got:?}");
    ann.respawn().await.unwrap();
    let back = |got: &[Seen]| respawned(got).is_some() && diamonds(got) == Some(5);
    let got = seen_until(&mut ann, back).await;
    assert_eq!(respawned(&got).map(|r| r.1), Some(BACK), "{got:?}");
    assert_eq!(diamonds(&got), Some(5), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cancelled_respawn_shows_the_death_screen_again() {
    let (instance, mut ann, _dir) = ann_with("test:respawn-stop").await;
    instance.command(KILL);
    assert!(died(&fought_until(&mut ann, died).await));
    ann.respawn().await.unwrap();
    let again = Fought::Died(String::new());
    let got = fought_until(&mut ann, |got| got.contains(&again)).await;
    assert!(got.contains(&again), "{got:?}");
    ann.respawn().await.unwrap();
    let got = seen_until(&mut ann, |got| respawned(got).is_some()).await;
    assert_eq!(respawned(&got).map(|r| r.1), Some(BACK), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_brings_the_dead_back_in_another_world() {
    let save = tempfile::tempdir().unwrap();
    let dir = scene::add(only("test:respawn-send"));
    let worlds = portals::worlds(&save.path().join("world"), "survival");
    let instance = portals::start(&plugins::config(&dir, &worlds)).await;
    let mut ann = with_diamonds(&instance).await;
    instance.command(KILL);
    assert!(died(&fought_until(&mut ann, died).await));
    ann.respawn().await.unwrap();
    let told = Seen::Message("asked for orewyn:world".into());
    let back = |got: &[Seen]| respawned(got).is_some() && got.contains(&told);
    let got = seen_until(&mut ann, back).await;
    assert_eq!(
        respawned(&got),
        Some(("orewyn:end", (0.5, 127.0, 0.5))),
        "{got:?}"
    );
    assert!(got.contains(&told), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn without_a_plugin_on_them_death_and_respawn_stay_as_they_are() {
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let mut ann = with_diamonds(&instance).await;
    instance.command(KILL);
    let dead = |got: &[Fought]| got.contains(&Fought::Health(0.0)) && died(got);
    let got = fought_until(&mut ann, dead).await;
    assert!(got.contains(&Fought::Health(0.0)), "{got:?}");
    assert!(died(&got), "{got:?}");
    instance.shutdown().await;
}
