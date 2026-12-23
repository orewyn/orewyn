//! Nether and end portals (milestone 0.2.3): a player lights a frame, travels, and returns to
//! the same portal; the save holds the portals where vanilla looks for them.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use orewyn::Instance;
use orewyn_config::Config;
use orewyn_storage::anvil::poi::PoiChunk;
use orewyn_storage::anvil::WorldFolder;
use orewyn_testclient::protocol::generated::types::{BlockFace, PlayerActionKind};
use orewyn_testclient::{Seen, TestClient};
use orewyn_world::behaviour::{
    BlockBehaviour, BlockView, ItemUse, Placed, Placement, Pos, Side, Traits, Used,
};
use orewyn_world::behaviour::Held;
use orewyn_world::ticks::{Reaction, TickRandom};

use crate::common;
use common::building::{HOTBAR, assert_blocks, item, joined, providers, state, state_of};
use common::logs;
use common::worlds::seen;

/// No flint and steel yet: a stick used on a block sets fire on the clicked side, and a blaze
/// rod an end portal.
struct Sticks {
    fire: u32,
    end_portal: u32,
}

impl BlockBehaviour for Sticks {
    fn claims(&self, _: &str) -> bool {
        false
    }

    fn place(&self, _: &dyn BlockView, _: &Placement<'_>) -> Placed {
        Placed::NotMine
    }

    fn update_shape(&self, _: &dyn BlockView, _: Pos, state: u32, _: Side, _: u32) -> u32 {
        state
    }

    fn use_item(&self, _: &dyn BlockView, used: &ItemUse<'_>, _: &mut TickRandom) -> Used {
        let state = match used.item {
            "minecraft:stick" => self.fire,
            "minecraft:blaze_rod" => self.end_portal,
            _ => return Used::NotMine,
        };
        let Some((block, side, _)) = used.clicked else {
            return Used::NotMine;
        };
        Used::Done {
            reaction: Reaction {
                blocks: vec![(side.from(block), state)],
                ..Reaction::default()
            },
            held: Held::Keep,
        }
    }

    fn traits(&self, _: u32) -> Traits {
        Traits {
            hardness: 0.0,
            needs_tool: false,
            full_cube: false,
            blocks_motion: false,
            fluid: false,
            leaves: false,
            replaceable: false,
        }
    }
}

/// An overworld, its Nether and its End in one save folder.
fn save(path: &Path, mode: &str) -> Config {
    logs::capture();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let table = |id: &str, kind: &str, spawn: &str| {
        format!(
            "[worlds.\"{id}\"]\ntype = \"minecraft:{kind}\"\ngame-mode = \"{mode}\"\n\
             generator = \"test:flat\"\nspawn = [{spawn}]\nstorage = \"vanilla:anvil\"\n\
             path = {:?}\n",
            path.display()
        )
    };
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [worlds]\nview-distance = 2\ndefault = \"orewyn:world\"\n{}{}{}",
        table("orewyn:world", "overworld", "0.5, 63.0, 0.5"),
        table("orewyn:nether", "the_nether", "0.5, 127.0, 0.5"),
        table("orewyn:end", "the_end", "0.5, 127.0, 0.5"),
    );
    Config::from_toml(&text).expect("test config")
}

async fn start(config: &Config) -> Instance {
    let sticks = Sticks {
        fire: state("fire").unwrap(),
        end_portal: state("end_portal").unwrap(),
    };
    let providers = providers("stone").block_behaviour(Arc::new(sticks));
    Instance::start_full(config, Vec::new(), None, &providers)
        .await
        .expect("instance starts")
}

async fn hold(client: &mut TestClient, name: &str) {
    client.set_creative_slot(HOTBAR, item(name)).await.unwrap();
}

async fn click(client: &mut TestClient, name: &str, at: Pos, face: BlockFace) {
    hold(client, name).await;
    client.use_item_on(at, face, 1).await.unwrap();
}

/// Waits until the client sees `want` at `at`.
async fn becomes(client: &mut TestClient, at: Pos, want: Option<u32>) {
    let [x, y, z] = at;
    for _ in 0..200 {
        if client.block_at(x, y, z) == want {
            break;
        }
        seen(client, 100).await;
    }
    assert_blocks(client, &[(at, want)]);
}

/// Where a travel put a client.
#[derive(Debug)]
struct Arrival {
    dimension: String,
    position: (f64, f64, f64),
}

/// Waits for the world change and the position that follows it, and confirms it.
async fn arrives(client: &mut TestClient) -> Arrival {
    let mut dimension = None;
    for _ in 0..600 {
        let next = client.next_seen(Duration::from_millis(100)).await.unwrap();
        match next {
            Some(Seen::Respawn { dimension: d, .. }) => dimension = Some(d),
            Some(Seen::Teleport { id, position, .. }) => {
                client.confirm_teleport(id, position).await.unwrap();
                if let Some(dimension) = dimension {
                    return Arrival {
                        dimension,
                        position,
                    };
                }
            }
            _ => {}
        }
    }
    panic!("no arrival: {:#?}", logs::lines());
}

/// The Nether portal of the tests: a 2 by 3 inside at x 1 and 2, y 64 to 66, z 3.
const INSIDE: [Pos; 6] = [
    [1, 64, 3],
    [2, 64, 3],
    [1, 65, 3],
    [2, 65, 3],
    [1, 66, 3],
    [2, 66, 3],
];
/// Where the client stands in it.
const STAND: (f64, f64, f64) = (2.0, 64.0, 3.5);

async fn build_frame(client: &mut TestClient) {
    // The bottom row and the two columns on the floor, then the top between the columns.
    for x in 0..4 {
        click(client, "obsidian", [x, 62, 3], BlockFace::Up).await;
    }
    for x in [0, 3] {
        for y in 63..67 {
            click(client, "obsidian", [x, y, 3], BlockFace::Up).await;
        }
    }
    click(client, "obsidian", [0, 67, 3], BlockFace::East).await;
    click(client, "obsidian", [3, 67, 3], BlockFace::West).await;
    becomes(client, [2, 67, 3], state("obsidian")).await;
}

async fn light(client: &mut TestClient) {
    click(client, "stick", [1, 63, 3], BlockFace::Up).await;
    for at in INSIDE {
        becomes(client, at, state_of("nether_portal[axis=x]")).await;
    }
}

async fn enter(client: &mut TestClient, (x, y, z): (f64, f64, f64)) {
    client.move_to(x, y, z).await.unwrap();
}

/// Steps out of the portal that the client arrived in and back into it.
async fn step_out_and_in(client: &mut TestClient, (x, y, z): (f64, f64, f64)) {
    client.move_to(x, y, z + 1.5).await.unwrap();
    seen(client, 1200).await;
    client.move_to(x, y, z).await.unwrap();
}

fn assert_near(got: (f64, f64, f64), want: (f64, f64, f64)) {
    let off = [got.0 - want.0, got.1 - want.1, got.2 - want.2];
    assert!(off.iter().all(|d| d.abs() < 1.0e-6), "{got:?}, not {want:?}");
}

/// The Nether portal blocks that the point of interest files of a dimension name.
fn indexed(path: &Path, dimension: &str, (x, _, z): (f64, f64, f64)) -> usize {
    let mut regions = WorldFolder::new(path).poi(dimension, false).unwrap();
    #[allow(clippy::cast_possible_truncation, reason = "a small position")]
    let chunk = |v: f64| v.floor() as i32 >> 4;
    let mut found = 0;
    for dx in -1..=1 {
        for dz in -1..=1 {
            let (cx, cz) = (chunk(x) + dx, chunk(z) + dz);
            let Some(nbt) = regions.read_nbt(cx, cz).unwrap() else {
                continue;
            };
            let poi = PoiChunk::decode(&nbt, "a test").unwrap();
            found += poi
                .sections
                .values()
                .flat_map(|s| s.records())
                .filter(|r| r.kind == "minecraft:nether_portal")
                .count();
        }
    }
    found
}

#[tokio::test]
async fn a_player_lights_a_portal_travels_and_returns_to_the_same_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = save(&path, "creative");
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    build_frame(&mut ann).await;
    light(&mut ann).await;

    enter(&mut ann, STAND).await;
    let nether = arrives(&mut ann).await;
    assert_eq!(nether.dimension, "orewyn:nether");
    let (x, y, z) = nether.position;
    #[allow(clippy::cast_possible_truncation, reason = "a small position")]
    let at = [x.floor() as i32, y.floor() as i32, z.floor() as i32];
    becomes(&mut ann, at, state_of("nether_portal[axis=x]")).await;
    // An eighth of the way, within the reach of the search and of a new portal.
    assert!(x.abs() < 24.0 && z.abs() < 24.0, "{nether:?}");
    // The player that stays in the portal does not travel again.
    let quiet = seen(&mut ann, 1500).await;
    assert!(!quiet.iter().any(|s| matches!(s, Seen::Respawn { .. })));

    step_out_and_in(&mut ann, nether.position).await;
    let back = arrives(&mut ann).await;
    assert_eq!(back.dimension, "orewyn:world");
    assert_near(back.position, STAND);
    // Left in the portal, the player would travel as soon as it joins again.
    enter(&mut ann, (0.5, 63.0, 0.5)).await;
    seen(&mut ann, 500).await;
    drop(ann);
    instance.shutdown().await;
    assert_eq!(indexed(&path, "minecraft:overworld", STAND), 6);
    assert_eq!(indexed(&path, "minecraft:the_nether", nether.position), 6);

    // After a restart the search finds the portal in the index of chunks that are not loaded.
    // Another player, so that no saved position is restored.
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Bob").await;
    enter(&mut ann, STAND).await;
    let again = arrives(&mut ann).await;
    assert_near(again.position, nether.position);
    instance.shutdown().await;
}

#[tokio::test]
async fn survival_waits_in_the_portal_and_a_broken_frame_ends_it() {
    let dir = tempfile::tempdir().unwrap();
    let config = save(&dir.path().join("world"), "creative");
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    build_frame(&mut ann).await;
    light(&mut ann).await;
    instance.command("gamemode survival Ann");
    seen(&mut ann, 300).await;
    enter(&mut ann, STAND).await;
    let early = seen(&mut ann, 2000).await;
    assert!(!early.iter().any(|s| matches!(s, Seen::Respawn { .. })), "{early:?}");
    assert_eq!(arrives(&mut ann).await.dimension, "orewyn:nether");

    instance.command("teleport Ann 0.5 63 0.5");
    instance.command("gamemode creative Ann");
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    becomes(&mut ann, INSIDE[0], state_of("nether_portal[axis=x]")).await;
    ann.dig(PlayerActionKind::StartDestroyBlock, [0, 65, 3], BlockFace::Up, 2)
        .await
        .unwrap();
    for at in INSIDE {
        becomes(&mut ann, at, state("air")).await;
    }
    instance.shutdown().await;
}

/// Where the eyes go: each frame with the way a player looks to place it, so that it faces
/// into the ring around (0, 63, 4).
fn ring() -> Vec<(Pos, f32)> {
    (-1..=1)
        .flat_map(|i| {
            [
                ([i, 63, 2], 180.0),
                ([i, 63, 6], 0.0),
                ([-2, 63, 4 + i], 90.0),
                ([2, 63, 4 + i], -90.0),
            ]
        })
        .collect()
}

#[tokio::test]
async fn twelve_eyes_open_an_end_portal_and_one_in_the_end_leads_back() {
    let dir = tempfile::tempdir().unwrap();
    let config = save(&dir.path().join("world"), "creative");
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    for ([x, y, z], yaw) in ring() {
        ann.look(yaw, 45.0).await.unwrap();
        click(&mut ann, "end_portal_frame", [x, y - 1, z], BlockFace::Up).await;
    }
    for (at, _) in ring() {
        click(&mut ann, "ender_eye", at, BlockFace::Up).await;
    }
    for (x, z) in (-1..=1).flat_map(|x| (3..=5).map(move |z| (x, z))) {
        becomes(&mut ann, [x, 63, z], state("end_portal")).await;
    }

    enter(&mut ann, (0.5, 63.0, 4.5)).await;
    let end = arrives(&mut ann).await;
    assert_eq!(end.dimension, "orewyn:end");
    assert_near(end.position, (100.5, 49.0, 0.5));
    becomes(&mut ann, [100, 48, 0], state("obsidian")).await;
    assert_blocks(&ann, &[([100, 50, 0], state("air")), ([102, 48, 2], state("obsidian"))]);

    click(&mut ann, "blaze_rod", [101, 48, 0], BlockFace::Up).await;
    becomes(&mut ann, [101, 49, 0], state("end_portal")).await;
    enter(&mut ann, (101.5, 49.0, 0.5)).await;
    for _ in 0..600 {
        let next = ann.next_seen(Duration::from_millis(100)).await.unwrap();
        if let Some(Seen::Respawn { dimension, position, .. }) = next {
            assert_eq!(dimension, "orewyn:world");
            assert_near(position, (0.5, 63.0, 0.5));
            instance.shutdown().await;
            return;
        }
    }
    panic!("no way back: {:#?}", logs::lines());
}
