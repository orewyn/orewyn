use super::*;
use crate::model::item::ItemKind;
use std::sync::Arc;

const VERSION: i32 = 4_000;

fn map(maps: &AnvilMaps, id: i32, scale: i8, locked: bool) -> ItemStack {
    let data = NbtCompound::new()
        .with("dimension", Nbt::String("minecraft:overworld".into()))
        .with("xCenter", Nbt::Int(64))
        .with("zCenter", Nbt::Int(-65))
        .with("scale", Nbt::Byte(scale))
        .with("locked", byte(locked))
        .with("trackingPosition", byte(false))
        .with("frames", Nbt::Int(1))
        .with("colors", Nbt::ByteArray(vec![5; PIXELS]));
    let values = data.iter().map(|(k, v)| (k, v.clone())).collect();
    let path = maps.path(&format!("maps/{id}.dat"));
    write_data(&path, VERSION, values).unwrap();
    let last = maps.last().unwrap().max(id);
    write_data(&maps.path(LAST), VERSION, vec![("map", Nbt::Int(last))]).unwrap();
    named("minecraft:filled_map", id)
}

fn named(item: &str, id: i32) -> ItemStack {
    let kind = Arc::new(ItemKind::plain(item, 1, 64));
    let kept = NbtCompound::new().with(ID, Nbt::Int(id));
    with(&kind, 3, 0, &kept).unwrap()
}

fn saved(maps: &AnvilMaps, id: i32) -> NbtCompound {
    maps.read(id).unwrap().unwrap()
}

/// What taking the offer of `change` saves and gives.
fn take(maps: &AnvilMaps, map: &ItemStack, change: MapChange) -> (ItemStack, NewMap) {
    let offered = maps.offer(map, change).unwrap();
    assert_eq!(offered.count, 1);
    let (stack, new) = maps.take(&offered, 0).unwrap();
    assert_eq!(components(&stack).get(MARK), None);
    assert_eq!(number(components(&stack).get(ID)), Some(new.id));
    maps.save(&[new]).unwrap();
    (stack, new)
}

#[test]
fn a_scaled_map_is_new_and_empty_on_the_grid_of_its_scale() {
    let dir = tempfile::tempdir().unwrap();
    let maps = AnvilMaps::new(dir.path(), VERSION);
    let source = map(&maps, 0, 0, false);
    let (_, new) = take(&maps, &source, MapChange::Scale);
    assert_eq!(new.from, 0);
    assert_ne!(new.id, new.from);
    let data = saved(&maps, new.id);
    assert_eq!(data.get("scale"), Some(&Nbt::Byte(1)));
    // Scale 1 covers 256 blocks: the grid cells have their centres at 256 * n + 64.
    assert_eq!(data.get("xCenter"), Some(&Nbt::Int(64)));
    assert_eq!(data.get("zCenter"), Some(&Nbt::Int(-192)));
    assert_eq!(data.get("colors"), Some(&Nbt::ByteArray(vec![0; PIXELS])));
    assert_eq!(data.get("trackingPosition"), Some(&Nbt::Byte(0)));
    assert_eq!(data.get("frames"), None);
    assert_eq!(maps.last().unwrap(), new.id);
}

#[test]
fn a_locked_map_keeps_its_drawing() {
    let dir = tempfile::tempdir().unwrap();
    let maps = AnvilMaps::new(dir.path(), VERSION);
    let source = map(&maps, 7, 2, false);
    let (_, new) = take(&maps, &source, MapChange::Lock);
    assert_eq!(new.id, 8);
    let data = saved(&maps, 8);
    assert_eq!(data.get("locked"), Some(&Nbt::Byte(1)));
    assert_eq!(data.get("scale"), Some(&Nbt::Byte(2)));
    assert_eq!(data.get("xCenter"), Some(&Nbt::Int(64)));
    assert_eq!(data.get("colors"), Some(&Nbt::ByteArray(vec![5; PIXELS])));
    assert_eq!(data.get("frames"), None);
    // The source is as it was.
    assert_eq!(saved(&maps, 7).get("locked"), Some(&Nbt::Byte(0)));
}

#[test]
fn several_takes_of_one_click_have_their_own_ids() {
    let dir = tempfile::tempdir().unwrap();
    let maps = AnvilMaps::new(dir.path(), VERSION);
    let source = map(&maps, 0, 0, false);
    let offered = maps.offer(&source, MapChange::Lock).unwrap();
    let (_, first) = maps.take(&offered, 0).unwrap();
    let (_, second) = maps.take(&offered, 1).unwrap();
    assert_eq!(second.id, first.id + 1);
}

#[test]
fn what_vanilla_does_not_change_is_not_offered() {
    let dir = tempfile::tempdir().unwrap();
    let maps = AnvilMaps::new(dir.path(), VERSION);
    let locked = map(&maps, 1, 0, true);
    assert_eq!(maps.offer(&locked, MapChange::Lock), None);
    assert_eq!(maps.offer(&locked, MapChange::Scale), None);
    let full = map(&maps, 2, MAX_SCALE, false);
    assert_eq!(maps.offer(&full, MapChange::Scale), None);
    assert!(maps.offer(&full, MapChange::Lock).is_some());
    // An explorer map locks and does not scale.
    map(&maps, 3, 0, false);
    let explorer = named("minecraft:swamp_hut_map", 3);
    assert_eq!(maps.offer(&explorer, MapChange::Scale), None);
    assert!(maps.offer(&explorer, MapChange::Lock).is_some());
    // No saved data.
    assert_eq!(
        maps.offer(&named("minecraft:filled_map", 99), MapChange::Lock),
        None
    );
}
