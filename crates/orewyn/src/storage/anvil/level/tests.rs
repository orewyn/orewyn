use super::*;

#[test]
fn a_new_world_keeps_its_seed_and_spawn() {
    let dir = tempfile::tempdir().unwrap();
    let world = WorldFolder::new(dir.path());
    assert_eq!(world.read_level_info().unwrap().seed, None);
    world
        .write_level_info("w", -77, (3, 70, -9), 5141, &Preset::Normal)
        .unwrap();
    let info = world.read_level_info().unwrap();
    assert_eq!(info.seed, Some(-77));
    assert_eq!(info.spawn, Some((3, 70, -9)));
    assert_eq!(info.data_version, Some(5141));
}

#[test]
fn an_update_leaves_the_other_keys_alone() {
    let dir = tempfile::tempdir().unwrap();
    let world = WorldFolder::new(dir.path());
    world
        .write_level_info("w", 1, (0, 64, 0), 5141, &Preset::Normal)
        .unwrap();
    let mut level = world.read_level_dat().unwrap();
    let mut d = data(&level).unwrap().clone();
    d.insert("Time", Nbt::Long(123_456));
    d.insert("SomethingFromAMod", Nbt::String("kept".into()));
    level.insert("Data", Nbt::Compound(d));
    write_gzip_nbt(&world.level_dat(), &level).unwrap();
    world
        .write_level_info("other name", 2, (5, 80, 5), 5141, &Preset::Normal)
        .unwrap();
    let level = world.read_level_dat().unwrap();
    let d = data(&level).unwrap();
    assert_eq!(d.get("Time"), Some(&Nbt::Long(123_456)));
    assert_eq!(
        d.get("SomethingFromAMod"),
        Some(&Nbt::String("kept".into()))
    );
    assert_eq!(d.get("LevelName"), Some(&Nbt::String("w".into())));
    assert_eq!(world.read_level_info().unwrap().seed, Some(2));
}
