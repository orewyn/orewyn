use alloc::vec;

use proptest::prelude::*;

use super::*;
use crate::{MAX_DEPTH, Nbt, NbtCompound};

fn holding(value: Tag) -> Compound {
    Compound::from([("v".into(), value)])
}

#[test]
fn a_compound_of_every_type_reads_back() {
    let values = [
        ("b", Tag::Byte(-1)),
        ("sh", Tag::Short(5)),
        ("i", Tag::Int(6)),
        ("lo", Tag::Long(7)),
        ("f", Tag::Float(1.5)),
        ("d", Tag::Double(8.0)),
        ("s", Tag::String("a\0é€😀".into())),
        ("l", Tag::List(vec![Tag::Float(1.5)])),
        ("empty", Tag::List(Vec::new())),
        ("c", Tag::Compound(Compound::new())),
        ("ba", Tag::ByteArray(vec![1, -2])),
        ("ia", Tag::IntArray(vec![3])),
        ("la", Tag::LongArray(vec![4])),
    ];
    let compound: Compound = values.into_iter().map(|(n, v)| (n.into(), v)).collect();
    assert_eq!(
        read_unnamed(&write_unnamed(&compound)),
        Ok(compound.clone())
    );
    assert_eq!(read(&write(&compound)), Ok(compound));
}

/// `hi 😀` as vanilla stores it, and as orewyn wrote it into files before (#2562).
#[test]
fn an_emoji_keeps_its_character_in_both_directions() {
    let vanilla = [
        10, 8, 0, 1, b'v', 0, 9, b'h', b'i', b' ', 0xed, 0xa0, 0xbd, 0xed, 0xb8, 0x80, 0,
    ];
    let said = holding(Tag::String("hi 😀".into()));
    assert_eq!(read_unnamed(&vanilla), Ok(said.clone()));
    assert_eq!(write_unnamed(&said), vanilla);
    let mut old = vec![10, 8, 0, 1, b'v', 0, 7];
    old.extend("hi 😀".bytes());
    old.push(0);
    assert_eq!(read_unnamed(&old), Ok(said));
    // An unpaired surrogate and a stray byte.
    for bad in [&[0xed, 0xa0, 0xbd][..], &[0xff, b'a', b'b']] {
        let mut bytes = vec![10, 8, 0, 1, b'v', 0, 3];
        bytes.extend(bad);
        bytes.push(0);
        assert!(read_unnamed(&bytes).is_err(), "{bad:?}");
    }
}

#[test]
fn a_mixed_list_is_written_as_vanilla_wraps_it() {
    let mixed = holding(Tag::List(vec![
        Tag::Int(1),
        Tag::Compound(holding(Tag::Byte(2))),
    ]));
    let wrapper = NbtCompound::new().with("", Nbt::Int(1));
    let plain = NbtCompound::new().with("v", Nbt::Byte(2));
    let bytes = write_unnamed(&mixed);
    let stored = NbtCompound::decode_stored(&mut bytes.as_slice()).unwrap();
    let Some(Nbt::List(list)) = stored.get("v") else {
        panic!("no list");
    };
    assert_eq!(list.items(), [Nbt::Compound(wrapper), Nbt::Compound(plain)]);
    assert_eq!(read_unnamed(&bytes), Ok(mixed));
}

#[test]
fn compounds_that_look_like_wrappers_read_back_as_they_were() {
    let looks = Tag::Compound(Compound::from([(String::new(), Tag::Int(1))]));
    let list = holding(Tag::List(vec![looks, Tag::Compound(Compound::new())]));
    assert_eq!(read_unnamed(&write_unnamed(&list)), Ok(list));
}

#[test]
fn the_last_of_two_names_wins() {
    let bytes = [10, 1, 0, 1, b'v', 1, 1, 0, 1, b'v', 2, 0];
    assert_eq!(read_unnamed(&bytes), Ok(holding(Tag::Byte(2))));
}

/// Bytes after a value without a name are an error, and after the root of a file they are not.
#[test]
fn trailing_bytes() {
    assert!(read_unnamed(&[10, 0, 0]).is_err());
    assert_eq!(read(&[10, 0, 0, 0, 0]), Ok(Compound::new()));
}

/// `levels` compounds and lists, one in the other, the root included.
fn nested(levels: usize, list: bool) -> Vec<u8> {
    let mut value = Tag::Compound(Compound::new());
    for _ in 2..levels {
        value = if list {
            Tag::List(vec![value])
        } else {
            Tag::Compound(holding(value))
        };
    }
    write_unnamed(&holding(value))
}

#[test]
fn reads_512_levels_and_refuses_513() {
    for list in [false, true] {
        assert!(read_unnamed(&nested(MAX_DEPTH, list)).is_ok());
        assert_eq!(
            read_unnamed(&nested(MAX_DEPTH + 1, list)),
            Err(Error::Nbt("tags nested too deep"))
        );
    }
}

#[test]
fn a_forged_length_does_not_allocate() {
    let mut forged = vec![10, 0, 0, 7, 0, 1, b'x'];
    forged.extend(i32::MAX.to_be_bytes());
    assert!(matches!(read(&forged), Err(Error::Nbt(_))));
}

#[test]
fn a_gzip_file_reads_back() {
    let root = holding(Tag::LongArray(vec![-1, 2]));
    let bytes = write(&root);
    let file = gzip::deflate(&bytes);
    assert_eq!(read(&gzip::inflate(&file, bytes.len()).unwrap()), Ok(root));
    assert!(matches!(gzip::inflate(&file, 4), Err(Error::Gzip(_))));
}

proptest! {
    #[test]
    fn any_bytes_read_without_a_panic(bytes in proptest::collection::vec(any::<u8>(), 0..200)) {
        let _ = read_unnamed(&bytes);
        let _ = read(&bytes);
    }
}
