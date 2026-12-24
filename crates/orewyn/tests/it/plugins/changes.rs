//! `orewyn:player/toggle-*`, `jump`, `settings`, `swap-hands`, `teleport` and `game-mode`:
//! plugins hear each once and refuse those that the instance can refuse (issue #513).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::play::serverbound::MovePlayerPos;
use orewyn::tools::testclient::protocol::generated::types::{InteractionHand, MoveFlags};
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use common::building::{HOTBAR, item, providers, world};
use common::clients::only;
use common::inventory::{Player, some, wear_elytra};
use common::plugins::{self, Dir};
use common::worlds::{join, seen};

/// Instance, world and region scope.
const SCOPES: [&str; 3] = ["", "scope = \"world\"", "scope = \"region\""];

/// Ann, joined and standing on the floor of a world of `mode`, and what she saw on the way.
async fn standing(dir: &Dir, mode: &str) -> (Instance, TestClient, Vec<Seen>) {
    let config = plugins::config(dir, &world(mode, 0.5, None));
    common::logs::capture();
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    // Not `building::joined`: what the world's game mode shows comes with the first chunks.
    let (mut ann, _) = join(&instance, "Ann").await;
    let mut got = seen(&mut ann, 3000).await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    got.extend(seen(&mut ann, 800).await);
    (instance, ann, got)
}

fn lines(got: &[Seen]) -> Vec<&str> {
    got.iter()
        .filter_map(|s| match s {
            Seen::Message(m) => Some(m.as_str()),
            _ => None,
        })
        .collect()
}

async fn said(ann: &mut TestClient) -> Vec<String> {
    let got = seen(ann, 700).await;
    lines(&got).into_iter().map(str::to_owned).collect()
}

/// A move that leaves the floor.
async fn leave_floor(ann: &mut TestClient, y: f64) {
    let flags = MoveFlags {
        on_ground: false,
        horizontal_collision: false,
    };
    let packet = MovePlayerPos {
        x: 0.5,
        y,
        z: 0.5,
        flags,
    };
    ann.send_packet(&packet).await.unwrap();
}

#[tokio::test]
async fn a_plugin_hears_each_change_once() {
    for scope in SCOPES {
        let dir = only("test:changes-see", scope);
        let (instance, mut ann, got) = standing(&dir, "creative").await;
        assert_eq!(lines(&got), ["mode World spectator creative"], "{scope}");

        ann.sneak(true).await.unwrap();
        ann.sneak(true).await.unwrap();
        assert_eq!(said(&mut ann).await, ["sneak true"], "{scope}");
        ann.sneak(false).await.unwrap();
        assert_eq!(said(&mut ann).await, ["sneak false"], "{scope}");
        ann.sprint(true).await.unwrap();
        assert_eq!(said(&mut ann).await, ["sprint true"], "{scope}");
        ann.sprint(false).await.unwrap();
        assert_eq!(said(&mut ann).await, ["sprint false"], "{scope}");

        // A client sends one move a tick, so the test does too.
        leave_floor(&mut ann, 63.4).await;
        assert_eq!(said(&mut ann).await, ["jump"], "{scope}");
        leave_floor(&mut ann, 63.7).await;
        ann.move_to(0.5, 63.0, 0.5).await.unwrap();
        assert_eq!(said(&mut ann).await, Vec::<String>::new(), "{scope}");

        ann.set_flying(true).await.unwrap();
        ann.set_flying(true).await.unwrap();
        assert_eq!(said(&mut ann).await, ["flight true"], "{scope}");
        ann.set_flying(false).await.unwrap();
        assert_eq!(said(&mut ann).await, ["flight false"], "{scope}");

        ann.set_view_distance(4).await.unwrap();
        assert_eq!(said(&mut ann).await, ["settings Some(4)"], "{scope}");

        wear_elytra(&instance, &mut ann, "Ann").await;
        leave_floor(&mut ann, 70.0).await;
        seen(&mut ann, 500).await;
        ann.glide().await.unwrap();
        assert_eq!(said(&mut ann).await, ["glide true"], "{scope}");
        ann.move_to(0.5, 63.0, 0.5).await.unwrap();
        assert_eq!(said(&mut ann).await, ["glide false"], "{scope}");

        ann.swap_hands().await.unwrap();
        assert_eq!(said(&mut ann).await, ["swap"], "{scope}");

        instance.command("gamemode survival Ann");
        let got = said(&mut ann).await;
        assert!(
            got.contains(&"mode Command creative survival".to_owned()),
            "{scope} {got:?}"
        );

        instance.command("tp Ann 5.5 64.0 0.5");
        let got = said(&mut ann).await;
        assert!(
            got.contains(&"teleport Command 5.5 64 0.5 orewyn:world".to_owned()),
            "{scope} {got:?}"
        );
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_plugin_teleport_and_game_mode_are_heard_with_their_cause() {
    let dir = only("test:changes-see", "")
        .toggle("test:setback", true)
        .toggle("test:creative", true);
    let (instance, _ann, got) = standing(&dir, "survival").await;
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
    let dir = only("test:changes-see", "");
    let (instance, mut ann, _) = standing(&dir, "creative").await;
    ann.set_creative_slot(HOTBAR, item("ender_pearl"))
        .await
        .unwrap();
    seen(&mut ann, 300).await;
    ann.use_item(InteractionHand::MainHand, (0.0, 60.0), 1)
        .await
        .unwrap();
    let got = seen(&mut ann, 3000).await;
    assert!(
        lines(&got)
            .iter()
            .any(|l| l.starts_with("teleport EnderPearl ")),
        "{got:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_refused_flight_hand_swap_teleport_and_game_mode_change_nothing() {
    for scope in SCOPES {
        // `changes-see` hears nothing of what was refused.
        let mut dir = only("test:changes-stop", scope).toggle("test:changes-see", true);
        if !scope.is_empty() {
            dir = dir.set("test:changes-see", scope);
        }
        let (instance, mut ann, got) = standing(&dir, "creative").await;
        // The world's own game mode was allowed.
        assert!(got.contains(&Seen::GameMode(1)), "{scope} {got:?}");

        ann.set_flying(true).await.unwrap();
        let got = seen(&mut ann, 700).await;
        assert!(
            got.iter()
                .any(|s| matches!(s, Seen::Abilities { flying: false, .. })),
            "{scope} {got:?}"
        );

        instance.command("gamemode survival Ann");
        instance.command("tp Ann 5.5 64.0 0.5");
        let got = seen(&mut ann, 700).await;
        assert!(
            !got.iter()
                .any(|s| matches!(s, Seen::GameMode(_) | Seen::Teleport { .. })),
            "{scope} {got:?}"
        );

        // A glide that was refused never began, so its landing is not told either.
        wear_elytra(&instance, &mut ann, "Ann").await;
        leave_floor(&mut ann, 70.0).await;
        seen(&mut ann, 500).await;
        ann.glide().await.unwrap();
        let mut got = said(&mut ann).await;
        ann.move_to(0.5, 63.0, 0.5).await.unwrap();
        got.extend(said(&mut ann).await);
        assert!(
            !got.iter().any(|l| l.starts_with("glide")),
            "{scope} {got:?}"
        );

        ann.set_creative_slot(HOTBAR, item("stone")).await.unwrap();
        seen(&mut ann, 300).await;
        ann.swap_hands().await.unwrap();
        let mut ann = Player::new(ann);
        ann.until(|p| p.own.at(36) == some("stone", 1)).await;
        assert_eq!(ann.own.at(45), None, "{scope}");
        instance.shutdown().await;
    }
}
