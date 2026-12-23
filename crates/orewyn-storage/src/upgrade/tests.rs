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

/// The hotfix changed no data, but every reader asks for its own version.
#[test]
fn data_of_26_4_gets_the_data_version_of_26_4_1() {
    let upgrade = VanillaUpgrade::new(5141);
    let version = |nbt: &NbtCompound| nbt.get("DataVersion").cloned();
    let chunk = NbtCompound::new().with("DataVersion", Nbt::Int(5136));
    let out = upgrade.upgrade(UPGRADE_CHUNK, 5136, &encode_to_vec(&chunk));
    let out = NbtCompound::decode(&mut out.unwrap().as_slice()).unwrap();
    assert_eq!(version(&out), Some(Nbt::Int(5141)));
    let level = NbtCompound::new().with("Data", Nbt::Compound(chunk));
    let out = upgrade.upgrade(UPGRADE_LEVEL, 5136, &encode_to_vec(&level));
    let out = NbtCompound::decode(&mut out.unwrap().as_slice()).unwrap();
    let data = out.get("Data").and_then(Nbt::as_compound).unwrap();
    assert_eq!(version(data), Some(Nbt::Int(5141)));
}
