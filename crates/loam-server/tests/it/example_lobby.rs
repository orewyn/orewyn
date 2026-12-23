//! The example lobby plugin and its island: what a client sees on the steampunk skyport, and
//! the match world for two players at the dock.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::lobby::{arrive, start, start_with, start_without_island};
use common::templates::make_template;
use common::worlds::seen;
use loam_testclient::protocol::generated::types::BlockFace;
use loam_testclient::{Seen, TestClient};
use loam_world::BlockRegistry;

/// The blocks that the kit built: `(position, block name)`.
const SIGHTS: [([i32; 3], &str); 6] = [
    ([0, 100, 0], "minecraft:glowstone"),
    ([4, 101, -5], "minecraft:lectern"),
    ([-4, 101, -5], "minecraft:bell"),
    ([-28, 102, 3], "minecraft:waxed_copper_bulb"),
    ([-1, 121, -18], "minecraft:smooth_quartz"),
    ([-18, 107, 15], "minecraft:waxed_copper_block"),
];

/// What the lobby tells a player when the island is not there.
const MISSING: &str = "generator = \"example:lobby-island\"";

/// The lit blocks of the departure clock at the airship dock.
fn lit_on_clock(client: &TestClient, registry: &BlockRegistry) -> usize {
    (105..=112)
        .flat_map(|y| (-7..=8).map(move |z| [-29, y, z]))
        .filter(|[x, y, z]| {
            let state = client.block_at(*x, *y, *z).unwrap_or(0);
            registry.block_name(state) == Some("minecraft:sea_lantern")
        })
        .count()
}

#[tokio::test]
async fn the_island_is_built_and_greets_the_player() {
    let (_dir, instance) = start().await;
    let (mut ann, got) = arrive(&instance, "Ann").await;
    let registry = common::flat::registry();
    for (at, name) in SIGHTS {
        let [x, y, z] = at;
        let state = ann.block_at(x, y, z).unwrap_or(0);
        let block = registry.block_name(state);
        assert_eq!(block, Some(name), "at {at:?}");
    }
    // The departure clock: digits that the lobby writes in blocks once a second, so wait
    // for them.
    let mut lit = 0;
    for _ in 0..20 {
        lit = lit_on_clock(&ann, &registry);
        if lit > 10 {
            break;
        }
        seen(&mut ann, 250).await;
    }
    assert!(lit > 10, "only {lit} lit blocks on the clock");
    let air = registry.state_id("minecraft:air", &[]);

    assert_eq!(ann.block_at(0, 40, 0), air, "the island floats");
    assert!(
        got.contains(&Seen::Message(
            "Welcome to loam:lobby. 1 players here.".into()
        )),
        "{got:?}"
    );
    let has = |f: fn(&Seen) -> bool| got.iter().any(f);
    assert!(has(
        |s| matches!(s, Seen::Title { title, .. } if title.contains("SKYPORT") || title.contains('L'))
    ));
    assert!(has(|s| matches!(s, Seen::Sidebar(_))), "{got:?}");
    assert!(
        !has(|s| matches!(s, Seen::Message(t) if t.contains(MISSING))),
        "{got:?}"
    );
    assert!(has(|s| matches!(s, Seen::BossBar { .. })), "{got:?}");
    assert!(has(|s| matches!(s, Seen::Particles(..))), "{got:?}");
    instance.shutdown().await;
}

/// The lit blocks of the greeting on the billboard south of the island.
fn greeting(client: &TestClient, registry: &BlockRegistry) -> Vec<[i32; 3]> {
    (108..=115)
        .flat_map(|y| (-27..=26).map(move |x| [x, y, 46]))
        .filter(|[x, y, z]| {
            let state = client.block_at(*x, *y, *z).unwrap_or(0);
            !matches!(registry.block_name(state), Some("minecraft:air") | None)
        })
        .collect()
}

#[tokio::test]
async fn the_billboard_greets_in_one_language_after_another() {
    let (_dir, instance) = start().await;
    let (mut ann, _) = arrive(&instance, "Ann").await;
    let registry = common::flat::registry();
    let mut texts: Vec<Vec<[i32; 3]>> = Vec::new();
    // A greeting stays three seconds, so ten seconds show at least three.
    for _ in 0..40 {
        seen(&mut ann, 250).await;
        let now = greeting(&ann, &registry);
        if !now.is_empty() && !texts.contains(&now) {
            texts.push(now);
        }
        if texts.len() >= 3 {
            break;
        }
    }
    assert!(texts.len() >= 3, "{} greetings", texts.len());
    instance.shutdown().await;
}

/// The `examples/void` config with the lobby plugin: a lobby with no island.
#[tokio::test]
async fn a_lobby_without_its_island_says_what_is_missing() {
    let (_dir, instance) = start_without_island().await;
    let (mut ann, mut got) = arrive(&instance, "Ann").await;
    got.extend(seen(&mut ann, 800).await);
    let told = |s: &&Seen| matches!(s, Seen::Message(t) if t.contains(MISSING));
    assert_eq!(got.iter().filter(told).count(), 1, "{got:?}");
    let (mut bob, mut got) = arrive(&instance, "Bob").await;
    got.extend(seen(&mut bob, 800).await);
    assert_eq!(got.iter().filter(told).count(), 1, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_departures_board_teleports_and_the_steam_cools_down() {
    let (_dir, instance) = start().await;
    let (mut ann, _) = arrive(&instance, "Ann").await;
    ann.use_item_on([4, 101, -5], BlockFace::Up, 1)
        .await
        .unwrap();
    let got = seen(&mut ann, 800).await;
    assert!(
        got.iter()
            .any(|s| matches!(s, Seen::MenuOpened { rows: 3, .. })),
        "{got:?}"
    );
    ann.click_menu(10, 0).await.unwrap();
    let got = seen(&mut ann, 800).await;
    let at = got.iter().find_map(|s| match s {
        Seen::Teleport { id, position, .. } => Some((*id, *position)),
        _ => None,
    });
    let (id, position) = at.unwrap_or_else(|| panic!("no teleport in {got:?}"));
    assert_eq!(position, (0.5, 101.0, -11.5));
    ann.confirm_teleport(id, position).await.unwrap();

    ann.swing().await.unwrap();
    seen(&mut ann, 300).await;
    ann.swing().await.unwrap();
    let got = seen(&mut ann, 800).await;
    assert!(
        got.iter()
            .any(|s| matches!(s, Seen::ActionBar(t) if t.starts_with("Boiler pressure"))),
        "{got:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_fall_returns_the_player_and_two_at_the_lamp_get_a_match_world() {
    let (_dir, instance) = start().await;
    let (mut ann, _) = arrive(&instance, "Ann").await;
    ann.move_to(60.0, 40.0, 60.0).await.unwrap();
    let got = seen(&mut ann, 800).await;
    let back = got.iter().find_map(|s| match s {
        Seen::Teleport { id, position, .. } => Some((*id, *position)),
        _ => None,
    });
    let (id, position) = back.unwrap_or_else(|| panic!("no rescue in {got:?}"));
    assert_eq!(position, (0.5, 101.0, 0.5));
    ann.confirm_teleport(id, position).await.unwrap();

    let (mut bob, _) = arrive(&instance, "Bob").await;
    ann.use_item_on([-28, 102, 3], BlockFace::Up, 2)
        .await
        .unwrap();
    bob.use_item_on([-28, 102, 3], BlockFace::Up, 3)
        .await
        .unwrap();
    for (who, client) in [("Ann", &mut ann), ("Bob", &mut bob)] {
        let got = seen(client, 1500).await;
        assert!(
            got.iter().any(
                |s| matches!(s, Seen::Respawn { dimension, .. } if dimension == "example:match-1")
            ),
            "{who}: {got:?}"
        );
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_match_world_is_a_copy_of_the_template_setting() {
    let tmp = tempfile::tempdir().unwrap();
    let arena = tmp.path().join("arena");
    make_template(&arena).await;
    let tables = format!(
        "[templates.\"example:arena\"]\nstorage = \"vanilla:anvil\"\npath = '{}'\n",
        arena.display()
    );
    let settings = "settings = { template = \"example:arena\" }";
    let (_dir, instance) = start_with(settings, &tables).await;
    let (mut ann, _) = arrive(&instance, "Ann").await;
    let (mut bob, _) = arrive(&instance, "Bob").await;
    ann.use_item_on([-28, 102, 3], BlockFace::Up, 2)
        .await
        .unwrap();
    bob.use_item_on([-28, 102, 3], BlockFace::Up, 3)
        .await
        .unwrap();
    let stone = common::flat::registry().state_id("minecraft:stone", &[]);
    for client in [&mut ann, &mut bob] {
        let mut got = Vec::new();
        for _ in 0..40 {
            got.extend(seen(client, 250).await);
            if client.block_at(1, 10, 1) == stone {
                break;
            }
        }
        assert_eq!(client.block_at(1, 10, 1), stone, "{got:?}");
    }
    instance.shutdown().await;
}
