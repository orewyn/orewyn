use super::*;

fn chunk() -> NbtCompound {
    NbtCompound::new()
        .with("DataVersion", Nbt::Int(OLDEST))
        .with("mod:kept", Nbt::Int(7))
}

#[test]
fn an_upgrade_sets_the_data_version_and_keeps_unknown_keys() {
    let mut data = chunk();
    VanillaUpgrade::new(5000)
        .upgrade_nbt(UPGRADE_CHUNK, OLDEST, &mut data)
        .unwrap();
    assert_eq!(data.get("DataVersion"), Some(&Nbt::Int(5000)));
    assert_eq!(data.get("mod:kept"), Some(&Nbt::Int(7)));
}

#[test]
fn data_older_than_1_18_is_refused() {
    let err = VanillaUpgrade::new(5000)
        .upgrade_nbt(UPGRADE_CHUNK, 2730, &mut chunk())
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("2730") && err.contains("--forceUpgrade"),
        "{err}"
    );
}

#[test]
fn data_of_26_4_passes_to_26_4_1_unchanged() {
    let upgrade = VanillaUpgrade::new(5141);
    assert_eq!(upgrade.upgrade("chunk", 5136, b"x"), Ok(b"x".to_vec()));
}
