//! `orewyn:player/toggle-*`, `jump`, `settings`, `swap-hands`, `teleport` and `game-mode`:
//! plugins hear each once and refuse those that the instance can refuse (issue #513).

use crate::common::barrier::synced;
use crate::common::clock::hurry;
use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{InteractionHand, PlayerInputFlags};
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use crate::melee_weapons::leave_floor;
use common::building::{HOTBAR, item, start_plugins, world};
use common::clients::only;
use common::inventory::{Player, some, wear_elytra};
use common::plugins::Dir;
use common::worlds::{join, nothing_for, seen, seen_until};

/// Ann, joined and standing on the floor of a world of `mode`, and what she saw on the way.
pub(crate) async fn standing(
    dir: &Dir,
    mode: &str,
    heard: impl Fn(&[Seen]) -> bool,
) -> (Instance, TestClient, Vec<Seen>) {
    common::logs::capture();
    let instance = start_plugins(dir, &world(mode, 0.5, None)).await;
    // Not `building::joined`: what the world's game mode shows comes with the first chunks.
    let (mut ann, _) = join(&instance, "Ann").await;
    let floor = |ann: &TestClient| ann.block_at(0, 62, 0).is_some();
    let mut got = seen_until(&mut ann, |ann, got| floor(ann) && heard(got)).await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    got.extend(synced(&mut ann).await);
    (instance, ann, got)
}

pub(crate) fn lines(got: &[Seen]) -> Vec<&str> {
    got.iter()
        .filter_map(|s| match s {
            Seen::Message(m) => Some(m.as_str()),
            _ => None,
        })
        .collect()
}

/// Waits for as many lines as `want`, which they must be, and for no more.
async fn says(ann: &mut TestClient, want: &[&str]) {
    let got = seen_until(ann, |_, got| lines(got).len() >= want.len()).await;
    assert_eq!(lines(&got), want);
    nothing_for(ann, 500, |s| matches!(s, Seen::Message(_))).await;
}

/// Waits until a plugin says `line`.
async fn hears(ann: &mut TestClient, line: &str) {
    seen_until(ann, |_, got| lines(got).contains(&line)).await;
}

/// The keys of the protocol with these held, by the letters that the test plugin says.
fn keys(held: &str) -> PlayerInputFlags {
    let has = |key| held.contains(key);
    PlayerInputFlags {
        forward: has('w'),
        backward: has('s'),
        left: has('a'),
        right: has('d'),
        jump: has('j'),
        shift: has('n'),
        sprint: has('r'),
    }
}

#[tokio::test]
async fn a_plugin_hears_and_reads_the_held_keys_when_they_change() {
    hurry();
    let dir = scene::add(only("test:changes-keys"));
    let heard = |_: &[Seen]| true;
    let (instance, mut ann, _) = standing(&dir, "creative", heard).await;

    // Standing still, and each key by itself.
    for held in ["w", "s", "a", "d", "j", "n", "r", "wajr", ""] {
        ann.hold_keys(keys(held)).await.unwrap();
        // The same keys again raise nothing.
        ann.hold_keys(keys(held)).await.unwrap();
        says(&mut ann, &[&format!("keys [{held}] read true")]).await;
    }

    // Held in place: a setback that the client has not confirmed drops its moves, not its keys.
    scene::teleport(&instance, "Ann", [3.5, 63.0, 0.5]);
    ann.hold_keys(keys("d")).await.unwrap();
    hears(&mut ann, "keys [d] read true").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_hears_each_change_once() {
    hurry();
    let dir = scene::add(only("test:changes-see"));
    let joined = |got: &[Seen]| !lines(got).is_empty();
    let (instance, mut ann, got) = standing(&dir, "creative", joined).await;
    assert_eq!(lines(&got), ["mode World spectator creative"]);

    ann.sneak(true).await.unwrap();
    ann.sneak(true).await.unwrap();
    says(&mut ann, &["sneak true"]).await;
    ann.sneak(false).await.unwrap();
    says(&mut ann, &["sneak false"]).await;
    ann.sprint(true).await.unwrap();
    says(&mut ann, &["sprint true"]).await;
    ann.sprint(false).await.unwrap();
    says(&mut ann, &["sprint false"]).await;

    // A client sends one move a tick, so the test does too.
    leave_floor(&mut ann, 63.4).await;
    says(&mut ann, &["jump"]).await;
    leave_floor(&mut ann, 63.7).await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    says(&mut ann, &[]).await;

    ann.set_flying(true).await.unwrap();
    ann.set_flying(true).await.unwrap();
    says(&mut ann, &["flight true"]).await;
    ann.set_flying(false).await.unwrap();
    says(&mut ann, &["flight false"]).await;

    ann.set_view_distance(4).await.unwrap();
    says(&mut ann, &["settings Some(4)"]).await;

    wear_elytra(&instance, &mut ann, "Ann").await;
    leave_floor(&mut ann, 70.0).await;
    says(&mut ann, &["jump"]).await;
    ann.glide().await.unwrap();
    says(&mut ann, &["glide true"]).await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    says(&mut ann, &["glide false"]).await;

    ann.swap_hands().await.unwrap();
    says(&mut ann, &["swap"]).await;

    instance.command("gamemode survival Ann");
    hears(&mut ann, "mode Command creative survival").await;

    instance.command("tp Ann 5.5 64.0 0.5");
    hears(&mut ann, "teleport Command 5.5 64 0.5 orewyn:world").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_teleport_and_game_mode_are_heard_with_their_cause() {
    let dir = scene::add(only("test:changes-see"))
        .toggle("test:setback", true)
        .toggle("test:creative", true);
    let both = |got: &[Seen]| {
        let got = lines(got);
        got.iter().any(|l| l.starts_with("teleport Plugin"))
            && got.iter().any(|l| l.starts_with("mode Plugin"))
    };
    let (instance, _ann, got) = standing(&dir, "survival", both).await;
    let got = lines(&got);
    assert!(
        got.contains(&"teleport Plugin 3.5 70 -2.5 orewyn:world"),
        "{got:?}"
    );
    assert!(got.contains(&"mode Plugin survival creative"), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_thrown_ender_pearl_raises_a_teleport() {
    hurry();
    let dir = scene::add(only("test:changes-see"));
    let (instance, mut ann, _) = standing(&dir, "creative", |_| true).await;
    ann.set_creative_slot(HOTBAR, item("ender_pearl"))
        .await
        .unwrap();
    seen(&mut ann, 300).await;
    ann.use_item(InteractionHand::MainHand, (0.0, 60.0), 1)
        .await
        .unwrap();
    seen_until(&mut ann, |_, got| {
        let pearled = |l: &&str| l.starts_with("teleport EnderPearl ");
        lines(got).iter().any(pearled)
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_refused_flight_hand_swap_teleport_and_game_mode_change_nothing() {
    hurry();
    // `changes-see` hears nothing of what was refused.
    let dir = scene::add(only("test:changes-stop")).toggle("test:changes-see", true);
    // The world's own game mode was allowed.
    let allowed = |got: &[Seen]| got.contains(&Seen::GameMode(1));
    let (instance, mut ann, _) = standing(&dir, "creative", allowed).await;

    ann.set_flying(true).await.unwrap();
    let grounded = |s: &Seen| matches!(s, Seen::Abilities { flying: false, .. });
    seen_until(&mut ann, |_, got| got.iter().any(grounded)).await;

    scene::gamemode(&instance, "Ann", "survival");
    scene::teleport(&instance, "Ann", [5.5, 64.0, 0.5]);
    nothing_for(&mut ann, 700, |s| {
        matches!(s, Seen::GameMode(_) | Seen::Teleport { .. })
    })
    .await;

    // A glide that was refused never began, so its landing is not told either.
    wear_elytra(&instance, &mut ann, "Ann").await;
    leave_floor(&mut ann, 70.0).await;
    hears(&mut ann, "jump").await;
    ann.glide().await.unwrap();
    let mut got = synced(&mut ann).await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    got.extend(synced(&mut ann).await);
    let glided = |l: &str| l.starts_with("glide");
    assert!(!lines(&got).iter().any(|l| glided(l)), "{got:?}");
    nothing_for(
        &mut ann,
        700,
        |s| matches!(s, Seen::Message(m) if glided(m)),
    )
    .await;

    ann.set_creative_slot(HOTBAR, item("stone")).await.unwrap();
    seen(&mut ann, 300).await;
    ann.swap_hands().await.unwrap();
    let mut ann = Player::new(ann);
    ann.until(|p| p.own.at(36) == some("stone", 1)).await;
    assert_eq!(ann.own.at(45), None);
    instance.shutdown().await;
}
