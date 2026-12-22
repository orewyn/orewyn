//! The chunk status names of a saved chunk.

use super::*;

#[test]
fn vanilla_statuses_without_a_step_map_to_the_nearest() {
    assert_eq!(
        status::from_name("minecraft:structure_starts"),
        Some(Status::Empty)
    );
    assert_eq!(
        status::from_name("minecraft:initialize_light"),
        Some(Status::Features)
    );
    assert_eq!(status::from_name("minecraft:spawn"), Some(Status::Light));
    assert_eq!(status::from_name("minecraft:full"), Some(Status::Full));
    assert_eq!(status::from_name("minecraft:nope"), None);
}

/// The chunk statuses of 26.4.1 (`reports/registries.json`). Vanilla refuses any other name.
const VANILLA_STATUSES: [&str; 11] = [
    "empty",
    "structure_starts",
    "structure_references",
    "noise_biomes",
    "biomes",
    "terrain",
    "features",
    "initialize_light",
    "light",
    "spawn",
    "full",
];

#[test]
fn every_status_is_written_and_read_with_a_vanilla_name() {
    let codec = codec();
    let mut c = chunk(&codec);
    for status in Status::ALL {
        c.status = status;
        let nbt = codec.encode(&c).unwrap();
        let name = nbt.get("status").and_then(Nbt::as_str).unwrap();
        let short = name.strip_prefix("minecraft:").unwrap();
        assert!(VANILLA_STATUSES.contains(&short), "{status:?} as {name}");
    }
    for name in VANILLA_STATUSES {
        let mut nbt = codec.encode(&c).unwrap();
        nbt.insert("status", Nbt::String(format!("minecraft:{name}")));
        assert!(codec.decode(&nbt).is_ok(), "{name}");
    }
}
