//! The fake blocks of `host:display`: one player sees them, the instance and the other
//! players do not (ADR i0518).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{join, message, seen};
use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::{Other, TestClient};

const WALL: [[i32; 3]; 3] = [[3, 70, 3], [3, 70, 4], [3, 70, 5]];
const GROUND: [i32; 3] = [3, 62, 3];
const SIGN: [i32; 3] = [5, 70, 3];

const LOBBY: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
    [worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 2\n\
    [worlds.\"orewyn:lobby\"]\ngenerator = \"test:flat\"\nspawn = [0.5, 64.0, 0.5]\n\
    [worlds.\"orewyn:arena\"]\ngenerator = \"test:flat\"\nspawn = [0.5, 100.0, 0.5]\n";

async fn start(dir: &plugins::Dir) -> Instance {
    let text = plugins::config_text(dir, LOBBY);
    let config = Config::from_toml(&text).expect("test config");
    let providers = WorldProviders::default().generator("test:flat", common::flat::flat());
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .expect("instance starts")
}

fn state(name: &str) -> Option<u32> {
    common::flat::registry().state_id(name, &[])
}

fn at(client: &TestClient, [x, y, z]: [i32; 3]) -> Option<u32> {
    client.block_at(x, y, z)
}

fn wall(client: &TestClient) -> [Option<u32>; 3] {
    WALL.map(|p| at(client, p))
}

/// Reads until both clients have been quiet about blocks for a while.
async fn settle(
    ann: &mut TestClient,
    bob: &mut TestClient,
) -> Vec<orewyn::tools::testclient::Seen> {
    let (got, _) = tokio::join!(seen(ann, 700), seen(bob, 700));
    got
}

/// The front text of the sign that the client was told of, as written NBT.
fn sign_text(client: &TestClient) -> Option<String> {
    let [x, y, z] = SIGN;
    let (_, data) = client.block_entity_at(x, y, z)?;
    Some(format!("{data:?}"))
}

#[tokio::test]
async fn a_fake_block_shows_to_one_player_until_it_is_cleared() {
    let air = state("minecraft:air");
    let stone = state("minecraft:stone");
    let dirt = state("minecraft:dirt");
    for scope in SCOPES {
        let dir = only("test:fakes", scope);
        let instance = start(&dir).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let (mut bob, _) = join(&instance, "Bob").await;
        settle(&mut ann, &mut bob).await;
        let ground = at(&bob, GROUND);
        assert_ne!(ground, air, "{scope}");

        for command in ["fake wall", "fake hole", "fake sign"] {
            ann.command(command).await.unwrap();
        }
        settle(&mut ann, &mut bob).await;
        assert_eq!(wall(&ann), [stone; 3], "{scope}");
        assert_eq!(wall(&bob), [air; 3], "{scope}");
        assert_eq!(at(&ann, GROUND), air, "{scope}");
        assert_eq!(at(&bob, GROUND), ground, "{scope}");
        let text = sign_text(&ann).expect("a sign");
        for part in ["Keep", "gold", "red", "has_glowing_text"] {
            assert!(text.contains(part), "{scope}: {text}");
        }
        assert_eq!(sign_text(&bob), None, "{scope}");

        ann.command("fake crack 5").await.unwrap();
        let cracks = |seen: Vec<Other>| -> Vec<_> {
            seen.into_iter()
                .filter_map(|o| match o {
                    Other::Cracked { id, block, stage } => Some((id < 0, block, stage)),
                    _ => None,
                })
                .collect()
        };
        let second = Duration::from_secs(1);
        let (got, other) = tokio::join!(ann.others_for(second), bob.others_for(second));
        assert_eq!(cracks(got.unwrap()), [(true, WALL[0], 5)], "{scope}");
        assert_eq!(cracks(other.unwrap()), [], "{scope}");

        ann.command("fake high").await.unwrap();
        let got = settle(&mut ann, &mut bob).await;
        assert!(
            got.contains(&message("refused true true")),
            "{scope}: {got:?}"
        );

        // A change of the real block stays hidden, and the instance never had the wall.
        ann.command("fake real").await.unwrap();
        let got = settle(&mut ann, &mut bob).await;
        assert!(
            got.contains(&message("real Some(\"minecraft:air\")")),
            "{scope}: {got:?}"
        );
        assert_eq!(wall(&bob), [dirt, air, air], "{scope}");
        assert_eq!(wall(&ann), [stone; 3], "{scope}");

        ann.command("fake away").await.unwrap();
        settle(&mut ann, &mut bob).await;
        assert_eq!(wall(&ann), [None; 3], "{scope}");
        ann.command("fake back").await.unwrap();
        settle(&mut ann, &mut bob).await;
        assert_eq!(wall(&ann), [stone; 3], "{scope}");
        assert_eq!(at(&ann, GROUND), air, "{scope}");
        assert!(sign_text(&ann).is_some(), "{scope}");

        ann.command("fake clear").await.unwrap();
        settle(&mut ann, &mut bob).await;
        assert_eq!(wall(&ann), [dirt, air, air], "{scope}");
        assert_eq!(at(&ann, GROUND), air, "{scope}");
        ann.command("fake clear-all").await.unwrap();
        settle(&mut ann, &mut bob).await;
        assert_eq!(at(&ann, GROUND), ground, "{scope}");
        assert_eq!(at(&ann, SIGN), air, "{scope}");

        // Without its package, the next reload removes the plugin.
        ann.command("fake wall").await.unwrap();
        settle(&mut ann, &mut bob).await;
        assert_eq!(wall(&ann), [stone; 3], "{scope}");
        std::fs::remove_dir_all(&dir.path).unwrap();
        seen(&mut ann, 4000).await;
        assert_eq!(wall(&ann), [dirt, air, air], "{scope}");
        instance.shutdown().await;
    }
}
