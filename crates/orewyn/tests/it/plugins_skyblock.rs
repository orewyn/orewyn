//! `example:skyblock`: the `SkyBlock` islands, made by a WebAssembly generator.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests fail loudly"
)]

use crate::common;

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;
use std::time::Duration;

use common::plugins;
use orewyn::{Instance, WorldProviders};
use orewyn_config::Config;
use orewyn_protocol::{Nbt, NbtCompound};
use orewyn_storage::anvil::WorldFolder;
use orewyn_testclient::{LoginOutcome, TestClient};

/// The view distance that reaches the sand island, 5 chunks west of the spawn.
const VIEW: i32 = 5;

/// Starts an instance whose only world is made by the generator, and joins it.
async fn play(world: &str) -> (Instance, TestClient, plugins::Dir) {
    let dir = plugins::example_of("orewyn_example_skyblock");
    let text = plugins::config_text(
        &dir,
        &format!(
            "[worlds]\nview-distance = {VIEW}\n[worlds.\"orewyn:world\"]\n\
             generator = \"example:skyblock\"\nspawn = [0.5, 64.0, 0.5]\n{world}"
        ),
    );
    let config = Config::from_toml(&text).expect("test config");
    let instance = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .expect("instance starts");
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    assert!(matches!(
        client.login("Steve", |_, _| {}).await.unwrap(),
        LoginOutcome::Finished(_)
    ));
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    let side = usize::try_from(2 * VIEW + 1).unwrap();
    let all = client
        .wait_for_chunks(side * side, Duration::from_mins(1))
        .await
        .unwrap();
    assert!(all, "got {:?}", client.chunk_positions());
    (instance, client, dir)
}

fn state(text: &str) -> u32 {
    let (name, properties) = text.split_once('[').unwrap_or((text, "]"));
    let properties: Vec<(&str, &str)> = properties
        .trim_end_matches(']')
        .split(',')
        .filter_map(|p| p.split_once('='))
        .collect();
    common::flat::registry()
        .state_id(&format!("minecraft:{name}"), &properties)
        .unwrap_or_else(|| panic!("no state {text}"))
}

/// How many blocks of each kind the client sees in a box. Air is left out.
fn census(client: &TestClient, x: Range<i32>, z: Range<i32>) -> BTreeMap<String, u32> {
    let registry = common::flat::registry();
    let mut out = BTreeMap::new();
    for x in x {
        for y in 50..90 {
            for z in z.clone() {
                let id = client.block_at(x, y, z).expect("the chunk is loaded");
                let name = registry
                    .block_name(id)
                    .unwrap()
                    .trim_start_matches("minecraft:");
                if name != "air" {
                    *out.entry(name.to_owned()).or_insert(0) += 1;
                }
            }
        }
    }
    out
}

fn counts(of: &[(&str, u32)]) -> BTreeMap<String, u32> {
    of.iter().map(|(n, c)| ((*n).to_owned(), *c)).collect()
}

/// The items of the chest at a position of a saved world, as `(item, count)` in slot order.
fn chest(world: &Path, dimension: &str, [x, y, z]: [i32; 3]) -> Vec<(String, i32)> {
    let mut regions = WorldFolder::new(world).dimension(dimension, false).unwrap();
    let chunk = regions.read_nbt(x >> 4, z >> 4).unwrap().expect("saved");
    let Some(Nbt::List(entities)) = chunk.get("block_entities") else {
        panic!("no block entities")
    };
    let at = |c: &NbtCompound| [c.get("x"), c.get("y"), c.get("z")].map(Option::<&Nbt>::cloned);
    let entity = entities
        .items()
        .iter()
        .filter_map(Nbt::as_compound)
        .find(|c| at(c) == [x, y, z].map(|v| Some(Nbt::Int(v))))
        .expect("a chest at the position");
    let Some(Nbt::List(items)) = entity.get("Items") else {
        panic!("no items")
    };
    items
        .items()
        .iter()
        .filter_map(Nbt::as_compound)
        .map(|item| match (item.get("id"), item.get("count")) {
            (Some(Nbt::String(id)), Some(Nbt::Int(n))) => (id.clone(), *n),
            other => panic!("not an item: {other:?}"),
        })
        .collect()
}

fn items(of: &[(&str, i32)]) -> Vec<(String, i32)> {
    of.iter()
        .map(|(n, c)| (format!("minecraft:{n}"), *c))
        .collect()
}

#[tokio::test]
async fn the_overworld_holds_the_two_islands_and_their_chests_are_saved() {
    let save = tempfile::tempdir().unwrap();
    let path = save.path().join("world");
    let storage = format!("storage = \"vanilla:anvil\"\npath = {:?}\n", path.display());
    let (instance, client, _dir) = play(&storage).await;

    assert_eq!(
        census(&client, -8..8, -10..8),
        counts(&[
            ("bedrock", 1),
            ("chest", 1),
            ("dirt", 54),
            ("grass_block", 26),
            ("oak_leaves", 52),
            ("oak_log", 6),
        ])
    );
    assert_eq!(
        census(&client, -72..-60, -6..6),
        counts(&[("cactus", 1), ("chest", 1), ("sand", 27)])
    );
    // Between them there is nothing.
    assert_eq!(census(&client, -60..-8, -10..8), BTreeMap::new());
    assert_eq!(client.block_at(0, 61, 0), Some(state("bedrock")));
    assert_eq!(
        client.block_at(0, 63, 0),
        Some(state("grass_block[snowy=false]"))
    );
    let chest_state = state("chest[facing=east,type=single,waterlogged=false]");
    assert_eq!(client.block_at(-4, 64, 0), Some(chest_state));
    // Leaves know how far their trunk is, so they do not decay.
    let leaf = state("oak_leaves[distance=4,persistent=false,waterlogged=false]");
    assert_eq!(client.block_at(-1, 67, -6), Some(leaf));

    drop(client);
    instance.shutdown().await;
    let overworld = "minecraft:overworld";
    assert_eq!(
        chest(&path, overworld, [-4, 64, 0]),
        items(&[("lava_bucket", 1), ("ice", 1)])
    );
    assert_eq!(
        chest(&path, overworld, [-67, 64, 0]),
        items(&[("obsidian", 10), ("melon_slice", 1), ("pumpkin_seeds", 1)])
    );
}

#[tokio::test]
async fn a_nether_world_holds_the_portal_island() {
    let save = tempfile::tempdir().unwrap();
    let path = save.path().join("world");
    let world = format!(
        "type = \"minecraft:the_nether\"\nstorage = \"vanilla:anvil\"\npath = {:?}\n",
        path.display()
    );
    let (instance, client, _dir) = play(&world).await;

    assert_eq!(
        census(&client, -8..8, -8..8),
        counts(&[
            ("brown_mushroom", 1),
            ("chest", 1),
            ("glowstone", 27),
            ("nether_portal", 6),
            ("obsidian", 10),
            ("red_mushroom", 1),
        ])
    );
    assert_eq!(
        client.block_at(0, 64, -2),
        Some(state("nether_portal[axis=x]"))
    );

    drop(client);
    instance.shutdown().await;
    assert_eq!(
        chest(&path, "minecraft:the_nether", [-1, 64, -1]),
        items(&[("birch_sapling", 1), ("sugar_cane", 1), ("ice", 1)])
    );
}
