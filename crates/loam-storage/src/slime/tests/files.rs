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
        let packed = crate::zstd::compress(data).unwrap();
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
}

#[test]
fn version_12_is_version_13_without_flags() {
    let format = slime();
    let mut before = image();
    for c in before.chunks.values_mut() {
        c.opaque.clear();
    }
    let bytes = format.encode(&before, &overworld()).unwrap();
    assert_eq!(bytes[7], 0);
    let mut old = bytes[..7].to_vec();
    old[2] = 12;
    old.extend_from_slice(&bytes[8..]);
    let after = format.decode(&old, &overworld()).unwrap();
    assert_eq!(after, format.decode(&bytes, &overworld()).unwrap());
}

/// The file `bytes` with another `DataVersion` in its header.
fn at_version(bytes: &[u8], version: i32) -> Vec<u8> {
    let mut out = bytes.to_vec();
    out[3..7].copy_from_slice(&version.to_be_bytes());
    out
}

#[test]
fn a_file_from_an_older_version_is_upgraded() {
    let format = slime();
    let good = format.encode(&image(), &overworld()).unwrap();
    let old = format
        .decode(&at_version(&good, 3955), &overworld())
        .unwrap();
    assert_eq!(old.chunks.len(), image().chunks.len());
}

#[test]
fn bad_files_are_refused_with_a_reason() {
    let format = slime();
    let good = format.encode(&image(), &overworld()).unwrap();
    let refused = |bytes: &[u8]| format.decode(bytes, &overworld()).unwrap_err();
    let with_version = |v: i32| refused(&at_version(&good, v));
    assert!(with_version(2730).contains("before 1.18"));
    assert!(with_version(VERSION + 1).contains("newer"));
    let mut bytes = good.clone();
    bytes[2] = 10;
    assert!(refused(&bytes).contains("versions 12 and 13"));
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
