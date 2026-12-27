//! `level.dat` and `data/minecraft/world_gen_settings.dat` of a world.
//!
//! In 26.4.1 the seed is in `world_gen_settings.dat`, and the spawn point is `Data.spawn.pos`
//! of `level.dat`. orewyn writes only what it owns (the seed, the spawn, the versions, the
//! name) and leaves every other key of an existing file unchanged.

use crate::wire::{Nbt, NbtCompound, NbtList};
use orewyn_shared::world::Preset;

use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::world::{WorldFolder, read_gzip_nbt};

mod difficulty;
mod gzip;
mod preset;

#[cfg(feature = "instance")]
pub(crate) use gzip::encode_gzip_nbt;
pub(crate) use gzip::write_gzip_nbt;

/// The `version` int of `level.dat`, the version of the level storage format.
const LEVEL_STORAGE_VERSION: i32 = 19_133;
const WORLD_GEN_SETTINGS: &str = "data/minecraft/world_gen_settings.dat";

/// What orewyn keeps in a world's files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelInfo {
    /// The seed, if the world has one.
    pub seed: Option<i64>,
    /// The spawn point, if the world has one.
    pub spawn: Option<(i32, i32, i32)>,
    /// The `DataVersion` of the files, if the world has them.
    pub data_version: Option<i32>,
}

fn data(root: &NbtCompound) -> Option<&NbtCompound> {
    root.get("Data").and_then(Nbt::as_compound)
}

impl WorldFolder {
    /// Reads the seed, spawn and `DataVersion` of the world. A missing file gives `None`s.
    ///
    /// # Errors
    ///
    /// Fails if a file exists but is not valid.
    pub fn read_level_info(&self) -> Result<LevelInfo, AnvilError> {
        let mut info = LevelInfo {
            seed: None,
            spawn: None,
            data_version: None,
        };
        if self.level_dat().exists() {
            let level = self.read_level_dat()?;
            if let Some(d) = data(&level) {
                if let Some(Nbt::Int(v)) = d.get("DataVersion") {
                    info.data_version = Some(*v);
                }
                let pos = d
                    .get("spawn")
                    .and_then(Nbt::as_compound)
                    .and_then(|s| s.get("pos"));
                if let Some(Nbt::IntArray(p)) = pos
                    && let [x, y, z] = p.as_slice()
                {
                    info.spawn = Some((*x, *y, *z));
                }
            }
        }
        let settings = self.root().join(WORLD_GEN_SETTINGS);
        if settings.exists() {
            let root = read_gzip_nbt(&settings)?;
            if let Some(Nbt::Long(seed)) = root
                .get("data")
                .and_then(Nbt::as_compound)
                .and_then(|d| d.get("seed"))
            {
                info.seed = Some(*seed);
            }
        }
        Ok(info)
    }

    /// The data packs that `level.dat` switches on and off; none without the file.
    ///
    /// # Errors
    ///
    /// Fails if the file exists but is not valid.
    #[cfg(feature = "instance")]
    pub(crate) fn read_data_packs(&self) -> Result<orewyn_datapack::Lists, AnvilError> {
        if !self.level_dat().exists() {
            return Ok(orewyn_datapack::Lists::default());
        }
        let level = self.read_level_dat()?;
        let packs = data(&level)
            .and_then(|d| d.get("DataPacks"))
            .and_then(Nbt::as_compound);
        let names = |key: &str| match packs.and_then(|p| p.get(key)) {
            Some(Nbt::List(list)) => list
                .items()
                .iter()
                .filter_map(|n| match n {
                    Nbt::String(name) => Some(name.clone()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        Ok(orewyn_datapack::Lists {
            enabled: names("Enabled"),
            disabled: names("Disabled"),
        })
    }

    /// The preset of the overworld in `world_gen_settings.dat`; `None` without the file or
    /// for a generator that orewyn does not make.
    ///
    /// # Errors
    ///
    /// Fails if the file exists but is not valid.
    pub fn read_preset(&self) -> Result<Option<Preset>, AnvilError> {
        let path = self.root().join(WORLD_GEN_SETTINGS);
        if !path.exists() {
            return Ok(None);
        }
        let root = read_gzip_nbt(&path)?;
        let generator = ["data", "dimensions", "minecraft:overworld", "generator"]
            .into_iter()
            .try_fold(&root, |of, key| of.get(key).and_then(Nbt::as_compound));
        Ok(generator.and_then(preset::read))
    }

    /// Creates `level.dat` and `world_gen_settings.dat` for a new world, or updates the seed
    /// and the spawn of existing ones and leaves every other key as it is. `preset` is the
    /// overworld of a new world.
    ///
    /// # Errors
    ///
    /// Fails if a file cannot be read or written.
    pub fn write_level_info(
        &self,
        name: &str,
        seed: i64,
        spawn: (i32, i32, i32),
        data_version: i32,
        preset: &Preset,
    ) -> Result<(), AnvilError> {
        let mut level = if self.level_dat().exists() {
            self.read_level_dat()?
        } else {
            new_level(name, data_version)
        };
        let mut d = data(&level).cloned().unwrap_or_default();
        d.insert("spawn", Nbt::Compound(spawn_nbt(spawn)));
        level.insert("Data", Nbt::Compound(d));
        write_gzip_nbt(&self.level_dat(), &level)?;
        let path = self.root().join(WORLD_GEN_SETTINGS);
        let mut settings = if path.exists() {
            read_gzip_nbt(&path)?
        } else {
            new_settings(data_version, preset)
        };
        let mut d = settings
            .get("data")
            .and_then(Nbt::as_compound)
            .cloned()
            .unwrap_or_default();
        d.insert("seed", Nbt::Long(seed));
        settings.insert("data", Nbt::Compound(d));
        write_gzip_nbt(&path, &settings)
    }
}

fn spawn_nbt((x, y, z): (i32, i32, i32)) -> NbtCompound {
    NbtCompound::new()
        .with("pos", Nbt::IntArray(vec![x, y, z]))
        .with("pitch", Nbt::Float(0.0))
        .with("yaw", Nbt::Float(0.0))
        .with("dimension", Nbt::String("minecraft:overworld".into()))
}

fn strings(items: &[&str]) -> Nbt {
    let list = items.iter().map(|s| Nbt::String((*s).into())).collect();
    Nbt::List(NbtList::new(list).unwrap_or_default())
}

/// A `level.dat` for a world that orewyn creates.
fn new_level(name: &str, data_version: i32) -> NbtCompound {
    let version = NbtCompound::new()
        .with("Id", Nbt::Int(data_version))
        .with("Name", Nbt::String(crate::version::VERSION_NAME.into()))
        .with("Series", Nbt::String("main".into()))
        .with("Snapshot", Nbt::Byte(0));
    let difficulty = NbtCompound::new()
        .with("difficulty", Nbt::String("easy".into()))
        .with("hardcore", Nbt::Byte(0))
        .with("locked", Nbt::Byte(0));
    let packs = NbtCompound::new()
        .with("Enabled", strings(&["vanilla"]))
        .with("Disabled", strings(&[]));
    let d = NbtCompound::new()
        .with("DataVersion", Nbt::Int(data_version))
        .with("version", Nbt::Int(LEVEL_STORAGE_VERSION))
        .with("Version", Nbt::Compound(version))
        .with("LevelName", Nbt::String(name.into()))
        .with("difficulty_settings", Nbt::Compound(difficulty))
        .with("DataPacks", Nbt::Compound(packs))
        .with("ServerBrands", strings(&["orewyn"]))
        .with("GameType", Nbt::Int(0))
        .with("Time", Nbt::Long(0))
        .with("LastPlayed", Nbt::Long(0))
        .with("allowCommands", Nbt::Byte(0))
        .with("initialized", Nbt::Byte(1))
        .with("WasModded", Nbt::Byte(0));
    NbtCompound::new().with("Data", Nbt::Compound(d))
}

/// A `world_gen_settings.dat` with the overworld of `overworld` and the vanilla Nether and End.
fn new_settings(data_version: i32, overworld: &Preset) -> NbtCompound {
    let of_type = |generator: NbtCompound, kind: &str| {
        Nbt::Compound(
            NbtCompound::new()
                .with("generator", Nbt::Compound(generator))
                .with("type", Nbt::String(format!("minecraft:{kind}"))),
        )
    };
    let dimension = |settings: &str, preset: Option<&str>, kind: &str| {
        let mut source = NbtCompound::new();
        if let Some(p) = preset {
            source.insert("preset", Nbt::String(format!("minecraft:{p}")));
            source.insert("type", Nbt::String("minecraft:multi_noise".into()));
        } else {
            source.insert("type", Nbt::String("minecraft:the_end".into()));
        }
        let generator = NbtCompound::new()
            .with("settings", Nbt::String(format!("minecraft:{settings}")))
            .with("biome_source", Nbt::Compound(source))
            .with("type", Nbt::String("minecraft:noise".into()));
        of_type(generator, kind)
    };
    let dimensions = NbtCompound::new()
        .with(
            "minecraft:overworld",
            of_type(preset::write(overworld), "overworld"),
        )
        .with(
            "minecraft:the_nether",
            dimension("nether", Some("nether"), "the_nether"),
        )
        .with("minecraft:the_end", dimension("end", None, "the_end"));
    let d = NbtCompound::new()
        .with("bonus_chest", Nbt::Byte(0))
        .with("seed", Nbt::Long(0))
        .with("generate_structures", Nbt::Byte(0))
        .with("dimensions", Nbt::Compound(dimensions));
    NbtCompound::new()
        .with("data", Nbt::Compound(d))
        .with("DataVersion", Nbt::Int(data_version))
}

#[cfg(test)]
mod tests;
