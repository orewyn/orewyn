use alloc::vec;

use super::*;

/// A tiny NBT writer for the tests.
fn named(kind: u8, name: &str, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![kind];
    out.extend(u16::try_from(name.len()).unwrap().to_be_bytes());
    out.extend(name.as_bytes());
    out.extend(payload);
    out
}

fn compound(entries: &[Vec<u8>]) -> Vec<u8> {
    let mut out: Vec<u8> = entries.concat();
    out.push(0);
    out
}

fn short(name: &str, v: i16) -> Vec<u8> {
    named(2, name, &v.to_be_bytes())
}

fn int(name: &str, v: i32) -> Vec<u8> {
    named(3, name, &v.to_be_bytes())
}

fn bytes(name: &str, v: &[u8]) -> Vec<u8> {
    let mut p = i32::try_from(v.len()).unwrap().to_be_bytes().to_vec();
    p.extend(v);
    named(7, name, &p)
}

fn ints(name: &str, v: &[i32]) -> Vec<u8> {
    let mut p = i32::try_from(v.len()).unwrap().to_be_bytes().to_vec();
    p.extend(v.iter().flat_map(|i| i.to_be_bytes()));
    named(11, name, &p)
}

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255];
    out.extend(miniz_oxide::deflate::compress_to_vec(data, 6));
    out.extend(gzip::crc32(data).to_le_bytes());
    out.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
    out
}

/// A 2 by 1 by 2 version 3 schematic: stone, air, then two dirt with index 300.
fn v3(data: &[u8], palette: &[(&str, i32)]) -> Vec<u8> {
    let palette: Vec<Vec<u8>> = palette.iter().map(|(n, i)| int(n, *i)).collect();
    let blocks = compound(&[
        named(10, "Palette", &compound(&palette)),
        bytes("Data", data),
    ]);
    let schematic = compound(&[
        int("Version", 3),
        int("DataVersion", 4325),
        short("Width", 2),
        short("Height", 1),
        short("Length", 2),
        ints("Offset", &[-1, 0, -1]),
        named(10, "Blocks", &blocks),
    ]);
    named(10, "", &compound(&[named(10, "Schematic", &schematic)]))
}

const PALETTE: [(&str, i32); 3] = [
    ("minecraft:air", 1),
    ("minecraft:stone", 0),
    ("minecraft:dirt", 2),
];

#[test]
fn reads_a_version_3_schematic() {
    let s = Schematic::read(&gzip(&v3(&[0, 1, 2, 2], &PALETTE))).unwrap();
    assert_eq!(
        (s.width, s.height, s.length, s.offset),
        (2, 1, 2, [-1, 0, -1])
    );
    assert_eq!(s.data_version, 4325);
    assert_eq!(s.block(0, 0, 0), Some("minecraft:stone"));
    assert_eq!(s.block(1, 0, 1), Some("minecraft:dirt"));
    assert_eq!(s.block(2, 0, 0), None);
    let all: Vec<_> = s.blocks().collect();
    assert_eq!(all[2], (BlockPos::new(0, 0, 1), "minecraft:dirt"));
}

#[test]
fn reads_multi_byte_varints() {
    let mut palette: Vec<(String, i32)> = (0..300).map(|i| (alloc::format!("b{i}"), i)).collect();
    palette.push((String::from("last"), 300));
    let refs: Vec<(&str, i32)> = palette.iter().map(|(n, i)| (n.as_str(), *i)).collect();
    // 300 is 0xAC 0x02 as a varint.
    let s = Schematic::from_nbt(&v3(&[0, 1, 0xAC, 0x02, 2], &refs)).unwrap();
    assert_eq!(s.block(0, 0, 1), Some("last"));
}

#[test]
fn reads_a_version_2_schematic() {
    let palette = compound(&[int("minecraft:stone", 0)]);
    let root = compound(&[
        int("Version", 2),
        short("Width", 1),
        short("Height", 1),
        short("Length", 1),
        named(10, "Palette", &palette),
        bytes("BlockData", &[0]),
    ]);
    let s = Schematic::from_nbt(&named(10, "Schematic", &root)).unwrap();
    assert_eq!(s.block(0, 0, 0), Some("minecraft:stone"));
}

#[test]
fn bad_data_fails() {
    let ok = v3(&[0, 1, 2, 2], &PALETTE);
    assert_eq!(
        Schematic::from_nbt(&v3(&[0, 1, 2], &PALETTE)).err(),
        Some(Error::BadData(
            "the block count is not width * height * length"
        ))
    );
    assert!(matches!(
        Schematic::from_nbt(&v3(&[0, 1, 2, 9], &PALETTE)),
        Err(Error::BadData(_))
    ));
    assert!(matches!(
        Schematic::from_nbt(&ok[..ok.len() - 3]),
        Err(Error::Nbt(_))
    ));
    assert!(matches!(Schematic::read(&ok), Err(Error::Gzip(_))));
    let mut z = gzip(&ok);
    let n = z.len();
    z[n - 8] ^= 1;
    assert!(matches!(Schematic::read(&z), Err(Error::Gzip(_))));
    let dup = [("a", 0), ("b", 0), ("c", 2)];
    assert!(matches!(
        Schematic::from_nbt(&v3(&[0, 0, 0, 0], &dup)),
        Err(Error::BadData(_))
    ));
}

#[test]
fn a_huge_size_fails_before_reading_blocks() {
    let root = compound(&[short("Width", -1), short("Height", -1), short("Length", -1)]);
    assert_eq!(
        Schematic::from_nbt(&named(10, "", &root)),
        Err(Error::TooLarge)
    );
}

#[test]
fn a_forged_length_does_not_allocate() {
    let mut forged = vec![10, 0, 0, 7, 0, 1, b'x'];
    forged.extend(i32::MAX.to_be_bytes());
    assert!(matches!(nbt::read(&forged), Err(Error::Nbt(_))));
}

#[test]
fn deep_nesting_fails() {
    let mut deep = vec![10, 0, 0];
    for _ in 0..40 {
        deep.extend([10, 0, 1, b'a']);
    }
    assert!(matches!(nbt::read(&deep), Err(Error::Nbt(_))));
}
