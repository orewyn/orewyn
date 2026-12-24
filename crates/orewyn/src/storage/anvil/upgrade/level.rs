//! `level.dat` of an older world: upgrade it and split the saved data out of it, as the
//! vanilla server does, after the files are where the current version expects them.

use crate::protocol::{Nbt, NbtCompound};
use orewyn_shared::world::provider::UPGRADE_LEVEL;

use super::{Backup, Upgrade, data_version, layout};
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::level::write_gzip_nbt;
use crate::storage::anvil::world::WorldFolder;

/// The keys of the upgraded `Data` that have a saved data file of their own.
const SPLIT: [(&str, &str); 7] = [
    ("game_rules", "data/minecraft/game_rules.dat"),
    (
        "world_gen_settings",
        "data/minecraft/world_gen_settings.dat",
    ),
    ("world_clocks", "data/minecraft/world_clocks.dat"),
    ("weather_data", "data/minecraft/weather.dat"),
    ("scheduled_events", "data/minecraft/scheduled_events.dat"),
    (
        "wandering_trader_migration_data",
        "data/minecraft/wandering_trader.dat",
    ),
    ("CustomBossEvents", "data/minecraft/custom_boss_events.dat"),
];
const DRAGON: &str = "dimensions/minecraft/the_end/data/minecraft/ender_dragon_fight.dat";
/// The world border goes to every dimension, its centre divided by the coordinate scale.
const BORDERS: [(&str, f64); 3] = [("overworld", 1.0), ("the_nether", 8.0), ("the_end", 1.0)];

/// Upgrades the world at `folder` from `from` to the current layout and `level.dat`.
/// `level.dat` is written last, so that a stopped upgrade runs again.
pub(crate) fn upgrade_world(
    folder: &WorldFolder,
    upgrade: &Upgrade,
    from: i32,
    current: i32,
) -> Result<(), AnvilError> {
    let level = folder.read_level_dat()?;
    let what = folder.level_dat().display().to_string();
    // A version that is too old fails here, before anything moves.
    let mut level = upgrade.apply(&what, UPGRADE_LEVEL, from, &level)?;
    let backup = Backup::new(folder.root(), from);
    backup.keep(&folder.level_dat())?;
    layout::migrate(folder.root(), &backup)?;
    let mut data = level
        .get("Data")
        .and_then(Nbt::as_compound)
        .cloned()
        .ok_or_else(|| AnvilError::corrupt(&what, "no Data compound"))?;
    for (key, file) in SPLIT {
        if let Some(Nbt::Compound(part)) = data.remove(key) {
            write_saved_data(folder, &backup, file, part, current)?;
        }
    }
    if let Some(Nbt::Compound(fight)) = data.remove("dragon_fight") {
        write_saved_data(folder, &backup, DRAGON, fight, current)?;
    }
    if let Some(Nbt::Compound(border)) = data.remove("world_border") {
        for (dimension, scale) in BORDERS {
            let file = format!("dimensions/minecraft/{dimension}/data/minecraft/world_border.dat");
            write_saved_data(folder, &backup, &file, scaled(&border, scale), current)?;
        }
    }
    debug_assert_eq!(data_version(&data), Some(current));
    level.insert("Data", Nbt::Compound(data));
    write_gzip_nbt(&folder.level_dat(), &level)
}

fn scaled(border: &NbtCompound, scale: f64) -> NbtCompound {
    let mut out = border.clone();
    for key in ["center_x", "center_z"] {
        if let Some(Nbt::Double(v)) = out.get(key) {
            let v = v / scale;
            out.insert(key, Nbt::Double(v));
        }
    }
    out
}

fn write_saved_data(
    folder: &WorldFolder,
    backup: &Backup,
    file: &str,
    data: NbtCompound,
    current: i32,
) -> Result<(), AnvilError> {
    let path = folder.root().join(file);
    backup.keep(&path)?;
    let root = NbtCompound::new()
        .with("data", Nbt::Compound(data))
        .with("DataVersion", Nbt::Int(current));
    write_gzip_nbt(&path, &root)
}
