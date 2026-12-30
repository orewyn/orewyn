//! A mob of a plugin, run as the mob template writes it (`test:mobs` is built from its
//! source): a client sees it walk around a wall to a player, keep out of lava, and go when
//! no player is near.

mod arena;
mod creepers;
mod cubes;
mod curl;
mod fly;
mod gear;
mod mannequins;
mod no_ai;
mod trading;
mod zombies;

use crate::common::clock::count_ticks;
use crate::common::clock::{InGame, hurry};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use orewyn::clock::{Clock as _, SystemClock};
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use arena::{Arena, WALL, in_lava};
use common::flat::{flat, registry};
use common::movement::PATIENCE;
use common::plugins;
use common::worlds::{join, messages_until, no_others_for, others_until};

async fn start(biome: Option<u32>) -> (Instance, plugins::Dir) {
    let dir = plugins::package_of("orewyn_test_mobs");
    let world = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
        [worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"creative\"\n\
        generator = \"test:arena\"\nphysics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\nspawn = [0.5, 63.0, 0.5]\n";
    let lava = registry().state_id("minecraft:lava", &[]).unwrap();
    let arena = Arc::new(Arena {
        flat: flat(),
        lava,
        biome,
    });
    let providers = WorldProviders::default().generator("test:arena", arena);
    let config = plugins::config(&dir, world);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    (instance, dir)
}

/// Each place that `seen` moves an entity to.
fn way(seen: &[Other]) -> Vec<(f64, f64, f64)> {
    let moved = |o: &Other| match o {
        Other::Moved { position, .. } => Some(*position),
        _ => None,
    };
    seen.iter().filter_map(moved).collect()
}

/// Whether this is beside the players.
fn arrived(&(x, _, z): &(f64, f64, f64)) -> bool {
    (x - 0.5).hypot(z - 0.5) < 2.0
}

#[tokio::test]
async fn a_plugin_mob_walks_around_a_wall_to_a_player_and_keeps_out_of_lava() {
    hurry();
    let (instance, _dir) = start(None).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    bob.wait_for_chunks(25, Duration::from_secs(30))
        .await
        .unwrap();

    ann.command("worm 8 63 0").await.unwrap();
    let (said, mut seen) = tokio::join!(
        messages_until(&mut ann, "The worm smells a player.", PATIENCE),
        others_until(&mut bob, |got| way(got).last().is_some_and(arrived))
    );
    assert_eq!(
        said.last().map(String::as_str),
        Some("The worm smells a player.")
    );
    // It stays there, and keeps out of the lava.
    let lava = |o: &Other| matches!(o, Other::Moved { position: p, .. } if in_lava(p.0, p.2));
    seen.extend(no_others_for(&mut bob, 2_000, lava).await);

    let way = way(&seen);
    assert!(way.iter().all(|&(x, _, z)| !in_lava(x, z)), "{way:?}");
    // It crosses the line of the wall past one of its ends.
    let wall = f64::from(WALL)..f64::from(WALL + 1);
    let at_wall = way.iter().filter(|&&(x, ..)| wall.contains(&x));
    assert!(at_wall.clone().count() > 0, "{way:?}");
    assert!(
        at_wall.into_iter().all(|&(.., z)| z < -3.0 || z >= 4.0),
        "{way:?}"
    );
    assert!(way.last().is_some_and(arrived), "{way:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_mob_far_from_every_player_goes() {
    let (instance, _dir) = start(None).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    ann.command("worm 300 63 0").await.unwrap();
    let said = messages_until(&mut ann, "The worm burrows away.", PATIENCE).await;
    assert_eq!(said, ["The worm burrows away."]);
    instance.shutdown().await;
}

/// The ID of a vanilla biome: the registry lists them by name.
fn biome_id(name: &str) -> u32 {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1/data/minecraft/worldgen/biome"
    );
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("run `cargo xtask extract-data`")
        .filter_map(|e| Some(e.ok()?.path().file_stem()?.to_str()?.to_owned()))
        .collect();
    names.sort();
    let at = names
        .iter()
        .position(|n| n == name)
        .expect("a vanilla biome");
    u32::try_from(at).unwrap()
}

/// Watches what `client` is told of the other entities, keeps those that are there, and
/// returns how often one moved.
async fn watch(client: &mut TestClient, mobs: &mut BTreeSet<i32>, ms: u64) -> usize {
    let mut moves = 0;
    for seen in client.others_in(Duration::from_millis(ms)).await.unwrap() {
        match seen {
            Other::Spawned { id, .. } => {
                mobs.insert(id);
            }
            Other::Removed(ids) => ids.iter().for_each(|id| {
                mobs.remove(id);
            }),
            Other::Moved { id, .. } if mobs.contains(&id) => moves += 1,
            _ => {}
        }
    }
    moves
}

#[tokio::test]
async fn a_plugin_mob_spawns_in_its_biome_within_its_cap_and_despawns() {
    hurry();
    let (instance, _dir) = start(Some(biome_id("desert"))).await;
    let (mut ann, _) = join(&instance, "Ann").await;

    let (mut mobs, mut moves) = (BTreeSet::new(), 0);
    // At least 8 s for the cap to show; up to 60 s for a loaded machine, whose
    // instance ticks more slowly, to spawn and steer one.
    for round in 0..120 {
        if round >= 16 && !mobs.is_empty() && moves > 0 {
            break;
        }
        moves += watch(&mut ann, &mut mobs, 500).await;
        // The cap of the ambient category.
        assert!(mobs.len() <= 15, "{} mobs", mobs.len());
    }
    assert!(!mobs.is_empty(), "nothing spawned");
    assert!(moves > 0, "the plugin steers none of them");

    // More than 128 blocks above them, they all despawn.
    instance.command("gamerule spawn_mobs false");
    instance.command("tp Ann 0.5 250 0.5");
    let deadline = SystemClock.now() + PATIENCE;
    while !mobs.is_empty() {
        let left = mobs.len();
        assert!(SystemClock.now() < deadline, "{left} mobs did not despawn");
        watch(&mut ann, &mut mobs, 250).await;
    }
    let spawned = |o: &Other| matches!(o, Other::Spawned { .. });
    no_others_for(&mut ann, 1_000, spawned).await;
    instance.shutdown().await;
}
