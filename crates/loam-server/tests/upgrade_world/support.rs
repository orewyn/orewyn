//! The reference worlds, and what a client sees of a world.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use loam_config::Config;
use loam_server::Instance;
use loam_testclient::{LoginOutcome, TestClient};

/// The chunks that the client sees, around chunk 0, 0. The references load -4..3, and the
/// biomes at the edge of a chunk depend on the next one, so the outer ring stays inside.
const DISTANCE: i32 = 2;

pub fn references() -> Vec<PathBuf> {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1/reference/upgrade");
    let mut out: Vec<PathBuf> = std::fs::read_dir(&root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("manifest.json").is_file())
        .collect();
    out.sort();
    if out.is_empty() {
        eprintln!("skipped: no reference worlds in {}", root.display());
    }
    out
}

pub fn copy_tree(from: &Path, to: &Path) {
    if from.is_dir() {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            copy_tree(&entry.path(), &to.join(entry.file_name()));
        }
    } else {
        std::fs::copy(from, to).unwrap();
    }
}

pub fn config(world: &Path, worlds: &str) -> Config {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [worlds]\nview-distance = {DISTANCE}\n{worlds}\
         [worlds.\"loam:world\"]\ngenerator = \"vanilla:overworld\"\nstorage = \"vanilla:anvil\"\n\
         lighting = \"vanilla:lighting\"\nspawn = [8, 200, 8]\npath = {:?}\n",
        world.display()
    );
    Config::from_toml(&text).expect("test config")
}

pub async fn start(world: &Path) -> Instance {
    Instance::start(&config(world, ""))
        .await
        .expect("instance starts")
}

/// What a client sees: the block, biome and both lights of each position, by chunk.
pub struct View(Vec<(Position, Seen)>);

type Position = (i32, i32, i32);
/// Block, biome, sky light and block light.
type Seen = [Option<u32>; 4];

pub async fn view(instance: &Instance) -> View {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    assert!(matches!(
        client.login("Steve", |_, _| {}).await.unwrap(),
        LoginOutcome::Finished(_)
    ));
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    let side = usize::try_from(2 * DISTANCE + 1).unwrap();
    let got = client
        .wait_for_chunks(side * side, Duration::from_mins(2))
        .await
        .unwrap();
    let n = client.chunk_positions().len();
    assert!(
        got,
        "{n} chunks arrived: {:#?}",
        crate::common::logs::lines()
    );
    let mut out = Vec::new();
    let blocks = -DISTANCE * 16..(DISTANCE + 1) * 16;
    for y in (-64..320).step_by(3) {
        for z in blocks.clone().step_by(3) {
            for x in blocks.clone().step_by(3) {
                let light = |sky| client.light_at(sky, x, y, z).map(u32::from);
                let seen = [
                    client.block_at(x, y, z),
                    client.biome_at(x, y, z),
                    light(true),
                    light(false),
                ];
                out.push(((x, y, z), seen));
            }
        }
    }
    View(out)
}

/// The first differences of two views, counted by what differs.
///
/// One difference is known (ADR, "biomes of an upgraded chunk"): vanilla takes a few cells
/// of `lush_caves` from the current generator. At most 1 position in 5000 may have vanilla's
/// `lush_caves` where Loam has the old biome.
pub fn differences(a: &View, b: &View, lush_caves: u32) -> String {
    let mut out = String::new();
    for (i, name) in ["block", "biome", "sky light", "block light"]
        .iter()
        .enumerate()
    {
        let mut wrong: Vec<_> =
            a.0.iter()
                .zip(&b.0)
                .filter(|(x, y)| x.1[i] != y.1[i])
                .collect();
        if i == 1 && wrong.len() * 5000 <= a.0.len() {
            wrong.retain(|(_, y)| y.1[i] != Some(lush_caves));
        }
        if let Some((x, y)) = wrong.first() {
            let _ = writeln!(
                out,
                "{} positions differ in {name}, first at {:?}: {:?} against vanilla's {:?}",
                wrong.len(),
                x.0,
                x.1[i],
                y.1[i]
            );
        }
    }
    out
}

/// The wire ID of `minecraft:lush_caves`.
pub fn lush_caves() -> u32 {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1/network.json"
    );
    let text = std::fs::read_to_string(path).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    let biomes = doc["registries"]["minecraft:worldgen/biome"]
        .as_array()
        .unwrap();
    let at = biomes
        .iter()
        .position(|b| b == "minecraft:lush_caves")
        .unwrap();
    u32::try_from(at).unwrap()
}
