//! `test:islands`: what a WebAssembly generator puts into a chunk reaches the client and the
//! saved world.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests fail loudly"
)]

use crate::common;

use std::path::Path;
use std::time::Duration;

use common::plugins;
use orewyn::instance::{Instance, WorldProviders};
use orewyn::config::Config;
use orewyn::protocol::{Nbt, NbtCompound};
use orewyn::storage::anvil::WorldFolder;
use orewyn::tools::testclient::{LoginOutcome, TestClient};

/// The view distance that reaches the sand island, 5 chunks west of the spawn.
const VIEW: i32 = 5;

/// Starts an instance whose only world is made by the generator, and joins it.
async fn play(world: &str) -> (Instance, TestClient, plugins::Dir) {
    let dir = plugins::package_of("orewyn_test_islands");
    let text = plugins::config_text(
        &dir,
        &format!(
            "[worlds]\nview-distance = {VIEW}\n[worlds.\"orewyn:world\"]\n\
             generator = \"test:islands\"\nspawn = [0.5, 64.0, 0.5]\n{world}"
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

#[tokio::test]
async fn blocks_properties_and_a_saved_chest_come_from_the_generator() {
    let save = tempfile::tempdir().unwrap();
    let path = save.path().join("world");
    let storage = format!("storage = \"vanilla:anvil\"\npath = {:?}\n", path.display());
    let (instance, client, _dir) = play(&storage).await;

    assert_eq!(
        client.block_at(0, 63, 0),
        Some(state("grass_block[snowy=false]"))
    );
    let chest_state = state("chest[facing=east,type=single,waterlogged=false]");
    assert_eq!(client.block_at(1, 63, 0), Some(chest_state));
    // Everything else is void.
    assert_eq!(client.block_at(2, 63, 0), Some(state("air")));

    drop(client);
    instance.shutdown().await;
    assert_eq!(
        chest(&path, "minecraft:overworld", [1, 63, 0]),
        [("minecraft:diamond".to_owned(), 3)]
    );
}

#[tokio::test]
async fn a_dimension_without_sky_light_gets_what_the_generator_makes_for_it() {
    let (instance, client, _dir) = play("type = \"minecraft:the_nether\"\n").await;
    assert_eq!(client.block_at(0, 63, 0), Some(state("glowstone")));
    assert_eq!(client.block_at(1, 63, 0), Some(state("air")));
    drop(client);
    instance.shutdown().await;
}
