//! The fake blocks of `host:display`: one player sees them, the instance and the other
//! players do not (ADR-0365).

use crate::common;
use crate::common::clock::count_ticks;

use common::clients::only;
use common::holds::until_holds;
use common::plugins;
use common::worlds::{join, message, no_others_for, others_until, seen_until, stays};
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
    let config = plugins::config(dir, LOBBY);
    let providers = WorldProviders::default().generator("test:flat", common::flat::flat());
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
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
    let dir = only("test:fakes");
    let instance = start(&dir).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let loaded = |c: &TestClient| wall(c) == [air; 3] && at(c, GROUND).is_some();
    until_holds(&mut ann, loaded).await;
    until_holds(&mut bob, loaded).await;
    let ground = at(&bob, GROUND);
    assert_ne!(ground, air);

    for command in ["fake wall", "fake hole", "fake sign"] {
        ann.command(command).await.unwrap();
    }
    let faked =
        |c: &TestClient| wall(c) == [stone; 3] && at(c, GROUND) == air && sign_text(c).is_some();
    until_holds(&mut ann, faked).await;
    let real =
        |c: &TestClient| wall(c) == [air; 3] && at(c, GROUND) == ground && sign_text(c).is_none();
    stays(&mut bob, 700, real).await;
    assert_eq!(wall(&ann), [stone; 3]);
    assert_eq!(wall(&bob), [air; 3]);
    assert_eq!(at(&ann, GROUND), air);
    assert_eq!(at(&bob, GROUND), ground);
    let text = sign_text(&ann).expect("a sign");
    for part in ["Keep", "gold", "red", "has_glowing_text"] {
        assert!(text.contains(part), "{text}");
    }
    assert_eq!(sign_text(&bob), None);

    ann.command("fake crack 5").await.unwrap();
    let cracks = |seen: &[Other]| -> Vec<_> {
        seen.iter()
            .filter_map(|o| match *o {
                Other::Cracked { id, block, stage } => Some((id < 0, block, stage)),
                _ => None,
            })
            .collect()
    };
    let cracked = |o: &Other| matches!(o, Other::Cracked { .. });
    let got = others_until(&mut ann, |got| got.iter().any(cracked)).await;
    assert_eq!(cracks(&got), [(true, WALL[0], 5)]);
    no_others_for(&mut bob, 1000, cracked).await;
    no_others_for(&mut ann, 100, cracked).await;

    ann.command("fake high").await.unwrap();
    let refused = message("refused true true");
    let got = seen_until(&mut ann, |_, got| got.contains(&refused)).await;
    assert!(got.contains(&refused), "{got:?}");

    // A change of the real block stays hidden, and the instance never had the wall.
    ann.command("fake real").await.unwrap();
    let said = message("real Some(\"minecraft:air\")");
    let got = seen_until(&mut ann, |_, got| got.contains(&said)).await;
    assert!(got.contains(&said), "{got:?}");
    until_holds(&mut bob, |c| wall(c) == [dirt, air, air]).await;
    stays(&mut ann, 700, |c| wall(c) == [stone; 3]).await;
    assert_eq!(wall(&bob), [dirt, air, air]);
    assert_eq!(wall(&ann), [stone; 3]);

    ann.command("fake away").await.unwrap();
    until_holds(&mut ann, |c| wall(c) == [None; 3]).await;
    assert_eq!(wall(&ann), [None; 3]);
    ann.command("fake back").await.unwrap();
    until_holds(&mut ann, faked).await;
    assert_eq!(wall(&ann), [stone; 3]);
    assert_eq!(at(&ann, GROUND), air);
    assert!(sign_text(&ann).is_some());

    ann.command("fake clear").await.unwrap();
    until_holds(&mut ann, |c| wall(c) == [dirt, air, air]).await;
    stays(&mut ann, 700, |c| at(c, GROUND) == air).await;
    assert_eq!(wall(&ann), [dirt, air, air]);
    assert_eq!(at(&ann, GROUND), air);
    ann.command("fake clear-all").await.unwrap();
    until_holds(&mut ann, |c| at(c, GROUND) == ground && at(c, SIGN) == air).await;
    assert_eq!(at(&ann, GROUND), ground);
    assert_eq!(at(&ann, SIGN), air);

    // Without its package, the next reload removes the plugin.
    ann.command("fake wall").await.unwrap();
    until_holds(&mut ann, |c| wall(c) == [stone; 3]).await;
    assert_eq!(wall(&ann), [stone; 3]);
    std::fs::remove_dir_all(&dir.path).unwrap();
    until_holds(&mut ann, |c| wall(c) == [dirt, air, air]).await;
    assert_eq!(wall(&ann), [dirt, air, air]);
    instance.shutdown().await;
}
