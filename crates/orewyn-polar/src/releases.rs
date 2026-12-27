#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

//! One file written by a release of the reference implementation for each format version, see
//! `releases/README.md`.

use crate::storage::whole::WorldFile as _;
use orewyn_shared::world::{BlockPos, ChunkPos, SectionLight};

use super::tests::{overworld, polar_at};

/// The `DataVersion` that the version 8 file was written with.
const NEWEST_DATA: i32 = 5136;

const FILES: [&[u8]; 8] = [
    include_bytes!("releases/v1.polar"),
    include_bytes!("releases/v2.polar"),
    include_bytes!("releases/v3.polar"),
    include_bytes!("releases/v4.polar"),
    include_bytes!("releases/v5.polar"),
    include_bytes!("releases/v6.polar"),
    include_bytes!("releases/v7.polar"),
    include_bytes!("releases/v8.polar"),
];

#[test]
fn a_file_of_every_version_that_the_reference_writes_is_read() {
    for (version, file) in (1..).zip(FILES) {
        let image = polar_at(NEWEST_DATA)
            .decode(file, &overworld())
            .unwrap_or_else(|error| panic!("version {version}: {error}"));
        let chunk = &image.chunks[&ChunkPos { x: 0, z: 0 }];
        // From version 6 a file says its data version. Those of 6 and 7 are older than the
        // newest, so they are upgraded: the test upgrader renames stone to dirt.
        let stone = if version == 6 || version == 7 { 5 } else { 1 };
        assert_eq!(chunk.block(0, -64, 0), Some(4), "version {version}");
        assert_eq!(chunk.block(1, -64, 0), Some(stone), "version {version}");
        assert_eq!(chunk.biome(0, -64, 0), Some(1), "version {version}");
        let chest = BlockPos { x: 1, y: 64, z: 0 };
        assert!(
            chunk.block_entities.contains_key(&chest),
            "version {version}"
        );
        let light = |of: &SectionLight| match of {
            SectionLight::Data(data) => data.first().copied(),
            SectionLight::Uniform(level) => Some(*level),
            SectionLight::Unlit => None,
        };
        assert_eq!(
            light(&chunk.light.block[1]),
            Some(0x0f),
            "version {version}"
        );
    }
}

/// The releases 1.0.x wrote a two byte major and minor number, which the reference itself now
/// reads as version 256 and refuses.
#[test]
fn a_file_of_the_1_0_releases_is_refused_like_the_reference_does() {
    let error = polar_at(NEWEST_DATA)
        .decode(include_bytes!("releases/v1.0.polar"), &overworld())
        .unwrap_err();
    assert!(error.contains("Polar version 256"), "{error}");
}
