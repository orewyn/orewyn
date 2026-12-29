//! The folder layout and the region files of a dimension.

use super::*;
use crate::Compression;
use crate::wire::Nbt;

#[test]
fn chunks_in_negative_regions_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let world = WorldFolder::new(dir.path());
    let regions = world.dimension("minecraft:overworld", true).unwrap();
    let mut nbt = Vec::new();
    NbtCompound::new()
        .with("xPos", Nbt::Int(-33))
        .encode_named("", &mut nbt);
    regions
        .write_chunk(-33, 5, &nbt, Compression::Zlib, 1)
        .unwrap();
    regions
        .write_chunk(40, -1, &nbt, Compression::Lz4, 1)
        .unwrap();
    assert_eq!(regions.chunks().unwrap(), vec![(-33, 5), (40, -1)]);
    let again = world.dimension("minecraft:overworld", false).unwrap();
    let c = again.read_nbt(-33, 5).unwrap().unwrap();
    assert_eq!(c.get("xPos"), Some(&Nbt::Int(-33)));
    assert_eq!(again.read_nbt(0, 0).unwrap(), None);
    assert!(
        dir.path()
            .join("dimensions/minecraft/overworld/region/r.-2.0.mca")
            .exists()
    );
}

/// A player who flies far touches region after region: the files do not stay open.
#[test]
fn region_files_that_are_not_used_close() {
    let dir = tempfile::tempdir().unwrap();
    let world = WorldFolder::new(dir.path());
    let regions = world.dimension("minecraft:overworld", true).unwrap();
    let far = i32::try_from(regions::OPEN_FILES).unwrap() + 6;
    for r in 0..far {
        let mut nbt = Vec::new();
        NbtCompound::new()
            .with("xPos", Nbt::Int(r * 32))
            .encode_named("", &mut nbt);
        regions
            .write_chunk(r * 32, 0, &nbt, Compression::Zlib, 1)
            .unwrap();
        assert!(regions.open_files() <= regions::OPEN_FILES);
    }
    assert_eq!(regions.open_files(), regions::OPEN_FILES);
    // A file that closed opens again with what was written to it.
    let first = regions.read_nbt(0, 0).unwrap().unwrap();
    assert_eq!(first.get("xPos"), Some(&Nbt::Int(0)));
    assert_eq!(
        regions.chunks().unwrap().len(),
        usize::try_from(far).unwrap()
    );
    assert_eq!(regions.open_files(), regions::OPEN_FILES);
}

/// A second handle on a file that a thread uses would give out its sectors twice.
#[test]
fn a_region_file_that_is_in_use_does_not_close() {
    let dir = tempfile::tempdir().unwrap();
    let world = WorldFolder::new(dir.path());
    let regions = world.dimension("minecraft:overworld", true).unwrap();
    let held = regions.hold(0, 0);
    let far = i32::try_from(regions::OPEN_FILES).unwrap() + 6;
    for r in 1..far {
        regions.hold(r * 32, 0);
    }
    assert!(std::sync::Arc::ptr_eq(&held, &regions.hold(0, 0)));
    assert_eq!(regions.open_files(), regions::OPEN_FILES);
}

#[test]
fn dimension_ids_are_checked() {
    let world = WorldFolder::new("/w");
    assert!(world.dimension_dir("minecraft:the_nether").is_ok());
    assert!(world.dimension_dir("pack:deep/sky").is_ok());
    for bad in ["overworld", "a:../b", "a:", ":b", "A:b", "a:b//c", "a/b:c"] {
        assert!(world.dimension_dir(bad).is_err(), "{bad}");
    }
}

/// The files of a world past NBT that have a reader.
const WORLD_FILES: [&str; 11] = [
    "level.dat",
    "data/minecraft/world_gen_settings.dat",
    "players/data/00000000-0000-0000-0000-000000000000.dat",
    "data/minecraft/game_rules.dat",
    "data/minecraft/weather.dat",
    "data/minecraft/world_clocks.dat",
    "data/minecraft/maps/0.dat",
    "data/minecraft/maps/last_id.dat",
    "dimensions/minecraft/overworld/data/minecraft/world_border.dat",
    "dimensions/minecraft/overworld/data/minecraft/chunk_tickets.dat",
    "dimensions/minecraft/overworld/data/orewyn/plugin_data.dat",
];

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(64))]

    #[test]
    fn any_world_file_is_read_or_refused(
        bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..256),
        raw in proptest::prelude::any::<bool>(),
    ) {
        // Also as the entries of a root compound.
        let compound = [&[10, 0, 0][..], &bytes, &[0]].concat();
        for nbt in [&bytes, &compound] {
            let data = if raw { nbt.clone() } else { orewyn_shared::nbt::gzip::deflate(nbt) };
            let dir = tempfile::tempdir().unwrap();
            for file in WORLD_FILES {
                let path = dir.path().join(file);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, &data).unwrap();
            }
            read_world(dir.path());
        }
    }
}

/// Every reader of the world at `root`.
fn read_world(root: &Path) {
    use crate::model::item::{ItemTable, MapStore as _};
    use crate::model::time::SavedClock as _;
    use crate::model::values::SavedValues as _;
    use crate::{AnvilClock, AnvilMaps, AnvilValues, OVERWORLD_CLOCK};

    let overworld = "minecraft:overworld";
    let world = WorldFolder::new(root);
    let _ = world.read_level_info();
    let _ = world.read_preset();
    let _ = world.read_difficulty();
    let _ = world.read_hardcore();
    let _ = world.read_player(uuid::Uuid::nil(), &ItemTable::default());
    let _ = world.read_player_values(uuid::Uuid::nil());
    let _ = world.read_game_rules();
    let _ = world.read_weather();
    let _ = world.read_world_border(overworld);
    let _ = world.read_tickets(overworld);
    let clock = AnvilClock {
        folder: root.to_owned(),
        clock: OVERWORLD_CLOCK,
        worlds: vec![overworld.to_owned()],
        read_only: true,
    };
    let _ = clock.read();
    let values = AnvilValues {
        folder: root.to_owned(),
        dimension: overworld.to_owned(),
        read_only: true,
    };
    let _ = values.read();
    let maps = AnvilMaps::new(root, 0).read_only(true);
    let _ = maps.read(0);
    let _ = maps.last_id();
}
