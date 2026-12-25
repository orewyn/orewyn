//! Slime maps and the tool that the Paper minigame hosts use: a file that the current
//! `AdvancedSlimePaper` wrote loads here, and a file that orewyn wrote loads there.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use orewyn::config::Config;
use orewyn::instance::convert::{End, WORLD, open};
use orewyn::storage::anvil::{ENTITIES_KEY, POI_KEY, Registries};
use orewyn::wire::{Decode as _, Nbt, NbtCompound, NbtList, encode_to_vec};
use orewyn_shared::world::ticks::{ChunkTicks, SavedTick, TickPriority};
use orewyn_shared::world::{
    BiomeRegistry, BlockEntity, BlockPos, BlockRegistry, Chunk, ChunkPos, Dimension, DimensionType,
    SavedPlaced, Status,
};

use crate::common::{flat, slime_tool::Tool};

/// The `DataVersion` of Minecraft 26.3, which the fetched tool is built for.
const TOOL_DATA_VERSION: i32 = 5023;

fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla")
}

fn blocks() -> BlockRegistry {
    let path = data()
        .join(orewyn::version::VERSION_NAME)
        .join("reports/blocks.json");
    BlockRegistry::from_report(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Saves `chunks` to a world of `storage` at `path`.
fn save(storage: &str, path: &Path, chunks: &[Chunk]) {
    let (world, _) = open(&config(), &end(storage, path), DimensionType::OVERWORLD).unwrap();
    world.save(WORLD, chunks).unwrap();
    world.close(WORLD).unwrap();
}

fn load(storage: &str, path: &Path, positions: &[ChunkPos]) -> Vec<Chunk> {
    let chunks = load_stored(storage, path, positions).into_iter();
    chunks.map(|c| c.expect("the chunk")).collect()
}

/// The chunks at `positions` that the world of `storage` at `path` holds.
pub(super) fn load_stored(
    storage: &str,
    path: &Path,
    positions: &[ChunkPos],
) -> Vec<Option<Chunk>> {
    let (world, _) = open(&config(), &end(storage, path), DimensionType::OVERWORLD).unwrap();
    let chunks = world.load(WORLD, positions).unwrap();
    world.close(WORLD).unwrap();
    chunks
}

fn config() -> Config {
    Config::from_toml(&format!("data-dir = '{}'\n", data().display())).unwrap()
}

fn end(storage: &str, path: &Path) -> End {
    End {
        storage: storage.to_owned(),
        path: path.display().to_string(),
    }
}

fn text(v: &str) -> Nbt {
    Nbt::String(v.to_owned())
}

fn doubles(v: [f64; 3]) -> Nbt {
    Nbt::List(NbtList::new(v.map(Nbt::Double).to_vec()).unwrap())
}

/// A chunk with a block in the lowest layer and one at y 0, a chest, a lectern (which is a
/// point of interest), an armor stand and a tick of each kind.
fn arena(x: i32) -> Chunk {
    let blocks = blocks();
    let state = |name: &str| blocks.state_id_or_default(name, &[]).expect(name);
    let glowstone = state("minecraft:glowstone");
    let stone = state("minecraft:stone");
    let chest = state("minecraft:chest");
    let lectern = state("minecraft:lectern");
    let biomes = BiomeRegistry::new(vec!["minecraft:plains".to_owned()]);
    let formats = Registries { blocks, biomes }.formats();
    let pos = ChunkPos { x, z: 0 };
    let mut c = Chunk::empty(pos, Dimension::OVERWORLD, formats, 0, 0);
    c.status = Status::Full;
    let at = |dx: i32, y: i32| BlockPos {
        x: x * 16 + dx,
        y,
        z: 5,
    };
    for (dx, y, block) in [
        (5, -64, stone),
        (5, 0, glowstone),
        (6, 0, chest),
        (7, 0, lectern),
    ] {
        let p = at(dx, y);
        c.set_block(p.x, p.y, p.z, block);
    }
    let nbt = encode_to_vec(&NbtCompound::new().with("id", text("minecraft:chest")));
    c.block_entities
        .insert(at(6, 0), BlockEntity { pos: at(6, 0), nbt });
    let tick = |name: &str, dx| SavedTick {
        pos: at(dx, 0),
        name: name.to_owned(),
        delay: 40,
        priority: TickPriority::Normal,
    };
    c.ticks.blocks = vec![tick("minecraft:glowstone", 5)];
    c.ticks.fluids = vec![tick("minecraft:water", 8)];
    let stand = NbtCompound::new()
        .with("id", text("minecraft:armor_stand"))
        .with("Pos", doubles([f64::from(x * 16) + 8.5, 0.0, 5.5]))
        .with("UUID", Nbt::IntArray(vec![x, 2, 3, 4]));
    let entities = NbtList::new(vec![Nbt::Compound(stand)]).unwrap();
    c.opaque = encode_to_vec(&NbtCompound::new().with(ENTITIES_KEY, Nbt::List(entities)));
    c
}

/// What a save must keep of a chunk.
#[derive(Debug, PartialEq)]
struct Kept {
    blocks: BTreeMap<(i32, i32, i32), u32>,
    block_entities: BTreeMap<BlockPos, BlockEntity>,
    ticks: ChunkTicks,
    /// The armour stands, each with its NBT apart.
    stands: Vec<(SavedPlaced, Nbt)>,
    poi: Option<Nbt>,
}

/// `nbt` with the keys of every compound in order: the tool keeps no order of keys.
pub(super) fn sorted(nbt: Nbt) -> Nbt {
    match nbt {
        Nbt::Compound(c) => {
            let by_key: BTreeMap<String, Nbt> = c.into_entries().collect();
            let mut out = NbtCompound::new();
            for (key, value) in by_key {
                out.insert(key, sorted(value));
            }
            Nbt::Compound(out)
        }
        Nbt::List(l) => {
            let items = l.into_items().into_iter().map(sorted).collect();
            Nbt::List(NbtList::new(items).unwrap())
        }
        other => other,
    }
}

fn apart(stand: &SavedPlaced) -> (SavedPlaced, Nbt) {
    let nbt = NbtCompound::decode(&mut stand.nbt.as_slice()).unwrap();
    let bare = SavedPlaced {
        nbt: Vec::new(),
        ..stand.clone()
    };
    (bare, sorted(Nbt::Compound(nbt)))
}

fn kept(c: &Chunk) -> Kept {
    let mut blocks = BTreeMap::new();
    for y in -64..320 {
        for x in c.pos.x * 16..c.pos.x * 16 + 16 {
            for z in 0..16 {
                if let Some(state) = c.block(x, y, z).filter(|s| *s != 0) {
                    blocks.insert((x, y, z), state);
                }
            }
        }
    }
    let mut opaque = NbtCompound::decode(&mut c.opaque.as_slice()).unwrap();
    Kept {
        blocks,
        block_entities: c.block_entities.clone(),
        ticks: c.ticks.clone(),
        stands: c.placed.iter().flatten().map(apart).collect(),
        poi: opaque.remove(POI_KEY).map(sorted),
    }
}

/// The arena as `vanilla:anvil` reads it back: what both directions start from and must keep.
fn source(dir: &Path) -> (PathBuf, Vec<ChunkPos>, Vec<Chunk>) {
    let world = dir.join("anvil");
    let chunks = [arena(-1), arena(0)];
    save("vanilla:anvil", &world, &chunks);
    let positions: Vec<ChunkPos> = chunks.iter().map(|c| c.pos).collect();
    let read = load("vanilla:anvil", &world, &positions);
    assert!(read.iter().all(|c| {
        let k = kept(c);
        !k.stands.is_empty() && k.poi.is_some() && !k.ticks.blocks.is_empty()
    }));
    (world, positions, read)
}

fn assert_same(found: &[Chunk], wanted: &[Chunk]) {
    assert_eq!(found.len(), wanted.len());
    for (found, wanted) in found.iter().zip(wanted) {
        assert_eq!(kept(found), kept(wanted), "chunk {:?}", wanted.pos);
    }
}

#[tokio::test]
async fn a_map_that_the_tool_wrote_loads() {
    let Some(tool) = Tool::find() else { return };
    let dir = tempfile::tempdir().unwrap();
    let (world, positions, chunks) = source(dir.path());
    let map = dir.path().join("tool.slime");
    let overworld = world.join("dimensions/minecraft/overworld");
    assert_eq!(tool.run("import", &overworld, &map), "2 chunks");
    let found = load("slime:storage", &map, &positions);
    // The tool's importer reads no ticks and no points of interest; a server with those settings
    // saves them, as `a_map_that_orewyn_wrote_loads_in_the_tool` shows.
    let imported: Vec<Kept> = chunks
        .iter()
        .map(|c| Kept {
            ticks: ChunkTicks::default(),
            poi: None,
            ..kept(c)
        })
        .collect();
    assert_eq!(found.iter().map(kept).collect::<Vec<_>>(), imported);
    // The tool's server runs an older version than orewyn, and its maps say so.
    let mut bytes = std::fs::read(&map).unwrap();
    bytes[3..7].copy_from_slice(&TOOL_DATA_VERSION.to_be_bytes());
    let older = dir.path().join("older.slime");
    std::fs::write(&older, bytes).unwrap();
    let found = load("slime:storage", &older, &positions);
    assert_eq!(found.iter().map(kept).collect::<Vec<_>>(), imported);
    // A client sees the map's blocks, not those of the world's generator.
    let blocks = blocks();
    let seen = flat::visit("slime:storage", &map, flat::flat()).await;
    let wanted =
        ["minecraft:stone", "minecraft:glowstone"].map(|n| blocks.state_id_or_default(n, &[]));
    assert_eq!(seen, wanted);
}

#[test]
fn a_map_that_orewyn_wrote_loads_in_the_tool() {
    let Some(tool) = Tool::find() else { return };
    let dir = tempfile::tempdir().unwrap();
    let (_, positions, chunks) = source(dir.path());
    let ours = dir.path().join("ours.slime");
    save("slime:storage", &ours, &chunks);
    // What the tool saves again is what it loaded.
    let theirs = dir.path().join("theirs.slime");
    assert_eq!(tool.run("rewrite", &ours, &theirs), "2 chunks");
    assert_same(&load("slime:storage", &theirs, &positions), &chunks);
}
