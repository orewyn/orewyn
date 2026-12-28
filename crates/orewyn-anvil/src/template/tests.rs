use super::*;
use crate::wire::NbtList;

#[test]
fn a_structure_may_not_list_more_blocks_than_its_box_holds() {
    let block = NbtCompound::default()
        .with("pos", ints([0; 3]))
        .with("state", Nbt::Int(0));
    let air = NbtCompound::default().with("id", Nbt::String("minecraft:air".to_owned()));
    let root = |count: usize| {
        NbtCompound::default()
            .with("size", ints([1; 3]))
            .with("palette", list(vec![Nbt::Compound(air.clone())]))
            .with("blocks", list(vec![Nbt::Compound(block.clone()); count]))
    };
    assert!(parse(&root(1)).is_some());
    assert!(parse(&root(2)).is_none());
}

#[test]
fn the_blocks_of_one_palette_entry_share_its_name_and_properties() {
    let block = NbtCompound::default()
        .with("pos", ints([0; 3]))
        .with("state", Nbt::Int(0));
    let axis = NbtCompound::default().with("axis", Nbt::String("x".to_owned()));
    let log = NbtCompound::default()
        .with("id", Nbt::String("minecraft:oak_log".to_owned()))
        .with("properties", Nbt::Compound(axis));
    let root = NbtCompound::default()
        .with("size", ints([2, 1, 1]))
        .with("palette", list(vec![Nbt::Compound(log)]))
        .with("blocks", list(vec![Nbt::Compound(block); 2]));
    let blocks = parse(&root).unwrap().blocks;
    // A copy for each block let a small file expand to gigabytes.
    assert!(std::ptr::eq(
        blocks[0].name.as_ptr(),
        blocks[1].name.as_ptr()
    ));
    assert!(std::ptr::eq(
        blocks[0].properties.as_ptr(),
        blocks[1].properties.as_ptr()
    ));
}

#[test]
fn a_structure_file_over_8_mebibytes_decompressed_is_refused() {
    let size = Nbt::List(NbtList::new(vec![Nbt::Int(0); 3]).unwrap());
    let empty = Nbt::List(NbtList::default());
    let root = NbtCompound::new()
        .with("size", size)
        .with("palette", empty.clone())
        .with("blocks", empty.clone())
        .with("entities", empty);
    let parse = |root: &NbtCompound| {
        let bytes = crate::level::encode_gzip_nbt(root).unwrap();
        parse_structure(&bytes, Path::new("a.nbt"))
    };
    assert!(parse(&root).is_ok());
    let padded = root.with("padding", Nbt::ByteArray(vec![0; 9 << 20]));
    assert!(parse(&padded).is_err());
}

proptest::proptest! {
    #[test]
    fn any_bytes_are_a_structure_file_or_an_error(
        bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..512),
        text in proptest::prelude::any::<String>(),
    ) {
        let path = Path::new("a");
        let _ = parse_structure(&bytes, path);
        let _ = parse_structure(&orewyn_shared::nbt::gzip::deflate(&bytes), path);
        let _ = super::super::parse_structure_json(&text, path);
    }
}
