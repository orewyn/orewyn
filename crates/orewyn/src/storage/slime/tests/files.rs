//! Files edited by hand: tick order, version 12 and refusals.

use super::*;

/// The chunk data of a version 13 file, to edit by hand.
fn unpack(bytes: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut input = cursor::Cursor::new(&bytes[8..]);
    (input.zstd("chunks").unwrap(), input.zstd("extra").unwrap())
}

fn pack(header: &[u8], chunks: &[u8], extra: &[u8]) -> Vec<u8> {
    let mut out = header.to_vec();
    for data in [chunks, extra] {
        let packed = crate::storage::zstd::compress(data).unwrap();
        out.extend(u32::try_from(packed.len()).unwrap().to_be_bytes());
        out.extend(u32::try_from(data.len()).unwrap().to_be_bytes());
        out.extend(packed);
    }
    out
}

fn find(data: &[u8], needle: &str) -> usize {
    data.windows(needle.len())
        .position(|w| w == needle.as_bytes())
        .unwrap()
}

#[test]
fn the_tick_parts_are_known_by_name_in_either_order() {
    let format = slime();
    let mut before = image();
    before.chunks.retain(|p, _| p.x == 5);
    let bytes = format.encode(&before, &overworld()).unwrap();
    let (mut chunks, extra) = unpack(&bytes);
    // Swap the two parts: each is a size, a root and one list, and both names have 11 letters.
    let start = |data: &[u8], name: &str| find(data, name) - 3 - 3 - 4;
    let (a, b) = (start(&chunks, "block_ticks"), start(&chunks, "fluid_ticks"));
    let size = |at: usize, data: &[u8]| {
        4 + usize::try_from(u32::from_be_bytes(data[at..at + 4].try_into().unwrap())).unwrap()
    };
    let (la, lb) = (size(a, &chunks), size(b, &chunks));
    assert_eq!(a + la, b);
    chunks[a..b + lb].rotate_left(la);
    let after = format
        .decode(&pack(&bytes[..8], &chunks, &extra), &overworld())
        .unwrap();
    let pos = ChunkPos { x: 5, z: 2 };
    assert_eq!(opaque(&after.chunks[&pos]), opaque(&before.chunks[&pos]));
    assert_eq!(after.chunks[&pos].ticks, before.chunks[&pos].ticks);
}

/// The chunk data of a version 13 file with no world flags, as version 12 lays it out: each
/// light array behind a byte of its own, block light first.
fn as_version_12(chunks: &[u8]) -> Vec<u8> {
    let mut input = cursor::Cursor::new(chunks);
    let count = input.i32().unwrap();
    let mut out = count.to_be_bytes().to_vec();
    let blob = |input: &mut cursor::Cursor<'_>, out: &mut Vec<u8>| {
        let bytes = input.blob("a part").unwrap();
        out.extend(i32::try_from(bytes.len()).unwrap().to_be_bytes());
        out.extend(bytes);
    };
    for _ in 0..count {
        let head = input.take(8).unwrap();
        let sections = input.i32().unwrap();
        out.extend(head);
        out.extend(sections.to_be_bytes());
        for _ in 0..sections {
            let flags = input.u8().unwrap();
            let sky = (flags & 2 != 0).then(|| input.take(2048).unwrap());
            let block = (flags & 1 != 0).then(|| input.take(2048).unwrap());
            for light in [block, sky] {
                out.push(u8::from(light.is_some()));
                out.extend(light.unwrap_or_default());
            }
            blob(&mut input, &mut out);
            blob(&mut input, &mut out);
        }
        // Heightmaps, block entities, entities and custom data.
        for _ in 0..4 {
            blob(&mut input, &mut out);
        }
    }
    input.finish().unwrap();
    out
}

#[test]
fn version_12_keeps_block_light_first_and_no_flags() {
    let format = slime();
    let mut before = image();
    for c in before.chunks.values_mut() {
        c.opaque.clear();
        c.ticks = orewyn_shared::world::ticks::ChunkTicks::default();
    }
    let bytes = format.encode(&before, &overworld()).unwrap();
    assert_eq!(bytes[7], 0);
    let (chunks, extra) = unpack(&bytes);
    let mut header = bytes[..7].to_vec();
    header[2] = 12;
    let old = pack(&header, &as_version_12(&chunks), &extra);
    let after = format.decode(&old, &overworld()).unwrap();
    assert_eq!(after, format.decode(&bytes, &overworld()).unwrap());
}

/// Before `DataVersion` 5116 the key of a chunk's status is `Status`. Under the new name the
/// upgrade reads no status, and the generator builds over the stored terrain (#2126).
#[test]
fn a_map_of_an_older_minecraft_keeps_finished_chunks() {
    let format = slime();
    let mut bytes = format.encode(&image(), &overworld()).unwrap();
    bytes[3..7].copy_from_slice(&2975_i32.to_be_bytes());
    let after = format.decode(&bytes, &overworld()).unwrap();
    assert!(after.chunks.values().all(|c| c.status == Status::Full));
}

#[test]
fn bad_files_are_refused_with_a_reason() {
    let format = slime();
    let good = format.encode(&image(), &overworld()).unwrap();
    let refused = |bytes: &[u8]| format.decode(bytes, &overworld()).unwrap_err();
    let with_version = |v: i32| {
        let mut bytes = good.clone();
        bytes[3..7].copy_from_slice(&v.to_be_bytes());
        refused(&bytes)
    };
    assert!(with_version(2730).contains("before 1.18"));
    // Data from 1.18 on is upgraded, not refused.
    let mut older = good.clone();
    older[3..7].copy_from_slice(&3955_i32.to_be_bytes());
    format.decode(&older, &overworld()).unwrap();
    assert!(with_version(VERSION + 1).contains("newer"));
    for version in [8, 14] {
        let mut bytes = good.clone();
        bytes[2] = version;
        assert!(refused(&bytes).contains("versions 9 to 13"));
    }
    assert!(refused(b"not a world").contains("not a Slime file"));
    for n in 0..good.len() {
        refused(&good[..n]);
    }
    let mut long = good.clone();
    long.push(0);
    assert!(refused(&long).contains("follow the end"));
    let nether = DimensionType {
        extent: Dimension::NETHER,
        ..overworld()
    };
    assert!(
        format
            .decode(&good, &nether)
            .unwrap_err()
            .contains("sections")
    );
}

proptest::proptest! {
    #[test]
    fn any_file_is_a_slime_world_or_an_error(
        bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..256),
        version in 9..14_u8,
        flags in proptest::prelude::any::<u8>(),
    ) {
        let slime = slime();
        let _ = slime.decode(&bytes, &overworld());
        // The same bytes as chunk data, behind a header and the compression.
        let mut file = vec![0xb1, 0x0b, version];
        if version == 9 {
            // Release byte, corner, width, depth and the mask of one chunk.
            file.extend([8, 0, 0, 0, 0, 0, 1, 0, 1, 1]);
        } else {
            file.extend(VERSION.to_be_bytes());
        }
        if version == 13 {
            file.push(flags);
        }
        let pack = |file: &mut Vec<u8>, part: &[u8]| {
            let packed = crate::storage::zstd::compress(part).unwrap();
            for size in [packed.len(), part.len()] {
                file.extend(u32::try_from(size).unwrap().to_be_bytes());
            }
            file.extend(packed);
        };
        pack(&mut file, &bytes);
        match version {
            9 => {
                pack(&mut file, &[]);
                file.push(0);
                pack(&mut file, &[]);
                pack(&mut file, &[]);
            }
            10 => (0..3).for_each(|_| pack(&mut file, &[])),
            _ => pack(&mut file, &[]),
        }
        let _ = slime.decode(&file, &overworld());
    }
}
