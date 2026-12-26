//! The files of a world past NBT: `level.dat`, the world generation settings, player data,
//! the saved data, maps, statistics and advancements. Any bytes are values or an error,
//! never a panic.
#![no_main]

use std::path::Path;
use std::sync::LazyLock;

use libfuzzer_sys::fuzz_target;
use orewyn::model::item::{ItemTable, MapChange, Maps as _, NewMap};
use orewyn::model::statistics::Statistics;
use orewyn::model::time::SavedClock as _;
use orewyn::model::values::SavedValues as _;
use orewyn::storage::anvil::{AnvilClock, AnvilMaps, AnvilValues, OVERWORLD_CLOCK, WorldFolder};
use orewyn::vanilla::progress::{Catalogue, Id, Progress, Tags};
use orewyn_fuzz::{put, scratch};
use orewyn_shared::nbt::gzip;
use uuid::Uuid;

const OVERWORLD: &str = "minecraft:overworld";
const PLAYER: &str = "00000000-0000-0000-0000-000000000000";

static CATALOGUE: LazyLock<Option<Catalogue>> = LazyLock::new(|| {
    let root = r#"{"criteria": {"a": {"trigger": "minecraft:impossible"}}}"#;
    let file = (
        Id::parse("fuzz:root").ok()?,
        serde_json::from_str(root).ok()?,
    );
    Catalogue::from_json([file], &Tags::default()).ok()
});

// The first byte says which file the rest is. A `.dat` file gets the rest as its NBT,
// gzipped, or as it is when the byte is over 127.
fuzz_target!(|data: &[u8]| {
    let Some((&kind, rest)) = data.split_first() else {
        return;
    };
    if let Ok(text) = std::str::from_utf8(rest) {
        texts(text);
    }
    let root = scratch("world-files");
    let bytes = if kind < 128 {
        gzip::deflate(rest)
    } else {
        rest.to_vec()
    };
    let player = format!("players/data/{PLAYER}.dat");
    let files = [
        "level.dat",
        "data/minecraft/world_gen_settings.dat",
        &player,
        "data/minecraft/game_rules.dat",
        "data/minecraft/weather.dat",
        "data/minecraft/world_clocks.dat",
        "data/minecraft/maps/0.dat",
        "data/minecraft/maps/last_id.dat",
        "dimensions/minecraft/overworld/data/minecraft/world_border.dat",
        "dimensions/minecraft/overworld/data/minecraft/chunk_tickets.dat",
        "dimensions/minecraft/overworld/data/orewyn/plugin_data.dat",
    ];
    let Some(file) = files.get(usize::from(kind % 128) % files.len()) else {
        return;
    };
    put(&root, file, &bytes);
    read(&root);
});

/// The JSON files of a player.
fn texts(text: &str) {
    let _ = Statistics::from_json(text);
    if let Some(catalogue) = CATALOGUE.as_ref() {
        if let Ok(progress) = Progress::from_json(catalogue, text) {
            let _ = progress.to_json(catalogue);
        }
    }
}

/// Every reader of the world at `root`.
fn read(root: &Path) {
    let world = WorldFolder::new(root);
    let _ = world.read_level_info();
    let _ = world.read_preset();
    let _ = world.read_difficulty();
    let _ = world.read_hardcore();
    let _ = world.read_player(Uuid::nil(), &ItemTable::default());
    let _ = world.read_player_values(Uuid::nil());
    let _ = world.read_game_rules();
    let _ = world.read_weather();
    let _ = world.read_world_border(OVERWORLD);
    let _ = world.read_tickets(OVERWORLD);
    let _ = AnvilClock {
        folder: root.to_owned(),
        clock: OVERWORLD_CLOCK,
        worlds: vec![OVERWORLD.to_owned()],
        read_only: true,
    }
    .read();
    let _ = AnvilValues {
        folder: root.to_owned(),
        dimension: OVERWORLD.to_owned(),
        read_only: true,
    }
    .read();
    // Scaling map 0 reads it and the last ID, and writes a new map from them.
    let scale = NewMap {
        id: 1,
        from: 0,
        change: MapChange::Scale,
    };
    let _ = AnvilMaps::new(root, 0).save(&[scale]);
}
