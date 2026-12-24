//! Reads the entity and POI files that the vanilla server wrote
//! (`cargo xtask reference-chunks --accept-eula --entities`). Without a
//! recording the test says so and passes: recording needs Java 25. That command
//! also reopens the files orewyn rewrote in the vanilla server.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test file"
)]

use crate::storage::common::recordings;

use std::collections::BTreeSet;
use std::path::PathBuf;

use orewyn::protocol::{Nbt, NbtCompound};
use orewyn::storage::anvil::entity::{Entity, EntityChunk, Family};
use orewyn::storage::anvil::poi::{PoiChunk, poi_type};
use orewyn::storage::anvil::{Regions, WorldFolder};
use orewyn_shared::world::poi::{Occupancy, poi_types};

use crate::storage::common::canonical;

const OVERWORLD: &str = "minecraft:overworld";

fn recording() -> Option<(WorldFolder, PathBuf)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let mut versions: Vec<_> = std::fs::read_dir(root).ok()?.flatten().collect();
    versions.sort_by_key(std::fs::DirEntry::file_name);
    let version = versions
        .into_iter()
        .rev()
        .map(|e| e.path())
        .find(|p| p.join("reference-entities").is_dir());
    if version.is_none() {
        recordings::skip(
            "no entity reference (run `cargo xtask reference-chunks --accept-eula --entities`)",
        );
    }
    let version = version?;
    Some((
        WorldFolder::new(version.join("reference-entities")),
        version,
    ))
}

fn each_chunk(regions: &mut Regions) -> Vec<(i32, i32, NbtCompound)> {
    let chunks = regions.chunks().unwrap();
    chunks
        .into_iter()
        .map(|(x, z)| (x, z, regions.read_nbt(x, z).unwrap().unwrap()))
        .collect()
}

fn flatten<'a>(entities: &'a [Entity], out: &mut Vec<&'a Entity>) {
    for entity in entities {
        out.push(entity);
        flatten(&entity.passengers, out);
    }
}

#[test]
fn vanilla_entities_round_trip_and_are_typed() {
    let Some((world, _)) = recording() else {
        return;
    };
    let mut regions = world.entities(OVERWORLD, false).unwrap();
    let mut seen = BTreeSet::new();
    for (x, z, nbt) in each_chunk(&mut regions) {
        let chunk = EntityChunk::decode(&nbt, "reference").unwrap();
        let again = chunk.encode(x, z);
        assert_eq!(canonical::compound(&again), canonical::compound(&nbt));
        let mut all = Vec::new();
        flatten(&chunk.entities, &mut all);
        for entity in all {
            let id = entity.id.clone().unwrap();
            seen.insert(id.clone());
            // A field with another type than the codec expects would be left in `extra`.
            let extra: Vec<&str> = entity.extra.iter().map(|(n, _)| n).collect();
            match entity.family {
                Family::Other => {}
                Family::ArmorStand(_) => {
                    for typed in ["Small", "ShowArms", "Pose", "equipment", "DisabledSlots"] {
                        assert!(!extra.contains(&typed), "{typed}");
                    }
                }
                _ => assert!(extra.is_empty(), "{id}: {extra:?}"),
            }
        }
    }
    for id in [
        "item",
        "experience_orb",
        "block_display",
        "item_display",
        "text_display",
        "interaction",
        "armor_stand",
        "item_frame",
        "glow_item_frame",
        "painting",
        "falling_block",
        "villager",
    ] {
        assert!(seen.contains(&format!("minecraft:{id}")), "{id}: {seen:?}");
    }
}

#[test]
fn vanilla_points_of_interest_round_trip_with_their_claims() {
    let Some((world, version)) = recording() else {
        return;
    };
    let report = std::fs::read_to_string(version.join("reports/registries.json")).unwrap();
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    let registry = report["minecraft:point_of_interest_type"]["entries"]
        .as_object()
        .unwrap();
    assert_eq!(registry.len(), orewyn::storage::anvil::poi::POI_TYPES.len());
    assert!(registry.keys().all(|k| poi_type(k).is_some()));

    let mut regions = world.poi(OVERWORLD, false).unwrap();
    let mut points = Vec::new();
    for (_, _, nbt) in each_chunk(&mut regions) {
        let chunk = PoiChunk::decode(&nbt, "reference").unwrap();
        let again = Nbt::Compound(chunk.encode());
        assert_eq!(
            canonical::canonical(&again),
            canonical::canonical(&Nbt::Compound(nbt))
        );
        points.extend(chunk.points());
    }
    let near = |p: [i32; 3]| {
        let gaps = p.into_iter().zip([16, -60, 20]);
        gaps.map(|(a, b)| i64::from(a - b).pow(2)).sum::<i64>() <= 64 * 64
    };
    let count = |id: &str, occupancy: Occupancy| {
        points
            .iter()
            .filter(|p| p.kind.id == id && near(p.pos) && occupancy.accepts(p))
            .count()
    };
    assert_eq!(count("minecraft:nether_portal", Occupancy::Any), 6);
    // The penned villager claimed the bed, the bell and the lectern beside it.
    assert_eq!(count("minecraft:home", Occupancy::IsOccupied), 1);
    assert_eq!(count("minecraft:meeting", Occupancy::IsOccupied), 1);
    assert_eq!(count("minecraft:librarian", Occupancy::IsOccupied), 1);
    assert_eq!(count("minecraft:librarian", Occupancy::HasSpace), 1);
}

#[test]
fn the_point_of_interest_tags_are_vanillas() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/vanilla/26.4.1/data/minecraft/tags/point_of_interest_type");
    let names = |tag: &str| {
        let types = poi_types(tag).unwrap();
        let mut ids: Vec<&str> = types.iter().map(|t| t.id).collect();
        ids.sort_unstable();
        ids
    };
    let mut tags = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let tag = path.file_stem().unwrap().to_str().unwrap();
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let mut want: Vec<&str> = json["values"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|v| {
                let value = v.as_str().unwrap();
                if value.starts_with('#') {
                    names(value)
                } else {
                    vec![poi_types(value).unwrap()[0].id]
                }
            })
            .collect();
        want.sort_unstable();
        assert_eq!(names(&format!("#minecraft:{tag}")), want, "{tag}");
        tags += 1;
    }
    assert_eq!(tags, 3);
}
