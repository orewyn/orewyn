use alloc::vec;

use super::*;
use crate::world::Vec3;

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
    let s = Schematic::read(&gzip::deflate(&v3(&[0, 1, 2, 2], &PALETTE))).unwrap();
    assert_eq!(
        (s.width, s.height, s.length, s.offset),
        (2, 1, 2, BlockPos::new(-1, 0, -1))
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
    let mut z = gzip::deflate(&ok);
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
fn a_written_schematic_reads_back() {
    // 200 block states make some palette indices two varint bytes long.
    let names: Vec<String> = (0..200).map(|i| alloc::format!("minecraft:b{i}")).collect();
    let mut s = Schematic::from_fn([10, 2, 10], 4325, |x, y, z| {
        names[usize::from(x) + usize::from(z) * 10 + usize::from(y) * 100].as_str()
    })
    .unwrap();
    s.offset = BlockPos::new(-5, 0, -5);
    // `{Lock: "key"}` as network NBT.
    let data = vec![
        10, 8, 0, 4, b'L', b'o', b'c', b'k', 0, 3, b'k', b'e', b'y', 0,
    ];
    s.block_entities.push(BlockEntity {
        pos: BlockPos::new(1, 1, 2),
        id: String::from("minecraft:chest"),
        data: data.clone(),
    });
    s.entities.push(Entity {
        pos: Vec3::new(0.5, 1.0, -0.25),
        id: String::from("minecraft:cow"),
        data,
    });
    assert_eq!(Schematic::read(&s.write().unwrap()), Ok(s));
}

#[test]
fn a_schematic_that_disagrees_with_itself_is_not_written() {
    let mut s = Schematic::from_fn([2, 1, 1], 1, |_, _, _| "minecraft:stone").unwrap();
    s.indices.pop();
    assert!(matches!(s.write(), Err(Error::BadData(_))));
    assert_eq!(
        Schematic::from_fn([u16::MAX; 3], 1, |_, _, _| "a"),
        Err(Error::TooLarge)
    );
}

#[test]
fn an_entity_of_a_version_2_file_keeps_the_keys_beside_its_position() {
    let double = |v: f64| v.to_be_bytes();
    let mut pos = vec![6, 0, 0, 0, 3];
    pos.extend([double(1.5), double(0.0), double(2.0)].concat());
    let id = [&[0, 13][..], b"minecraft:cow"].concat();
    let entity = compound(&[named(9, "Pos", &pos), named(8, "Id", &id), int("Age", -100)]);
    let list = [&[10, 0, 0, 0, 1][..], &entity].concat();
    let schematic = compound(&[
        short("Width", 1),
        short("Height", 1),
        short("Length", 1),
        named(10, "Palette", &compound(&[int("minecraft:air", 0)])),
        bytes("BlockData", &[0]),
        named(9, "Entities", &list),
    ]);
    let s = Schematic::from_nbt(&named(10, "Schematic", &schematic)).unwrap();
    let data = [vec![10], compound(&[int("Age", -100)])].concat();
    let cow = Entity {
        pos: Vec3::new(1.5, 0.0, 2.0),
        id: String::from("minecraft:cow"),
        data,
    };
    assert_eq!(s.entities, [cow]);
}

proptest::proptest! {
    #[test]
    fn any_bytes_are_a_schematic_or_an_error(
        bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..512),
        at in proptest::prelude::any::<proptest::sample::Index>(),
        byte in proptest::prelude::any::<u8>(),
    ) {
        let _ = Schematic::read(&bytes);
        let _ = Schematic::from_nbt(&bytes);
        let mut damaged = vec![10, 0, 0];
        damaged.extend_from_slice(&bytes);
        let at = at.index(damaged.len());
        damaged[at] = byte;
        let _ = Schematic::from_nbt(&damaged);
    }
}
