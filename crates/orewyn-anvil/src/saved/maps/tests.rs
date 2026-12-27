use super::*;
use crate::model::map::{MapFrame, SIDE};

const VERSION: i32 = 4_000;

fn named(item: &str, id: i32) -> ItemStack {
    let kind = Arc::new(ItemKind::plain(item, 1, 64));
    let kept = NbtCompound::new().with(ID, Nbt::Int(id));
    with(&kind, 3, 0, &kept).unwrap()
}

#[test]
fn a_written_map_reads_back_and_counts_its_id() {
    let dir = tempfile::tempdir().unwrap();
    let maps = AnvilMaps::new(dir.path(), VERSION);
    let mut map = MapData::fresh("minecraft:overworld", [10, -70], 2);
    map.colors[SIDE] = 200;
    map.locked = true;
    map.frames.push(MapFrame {
        pos: [1, 64, -2],
        rotation: 90,
        entity: 12,
    });
    assert_eq!(maps.last_id(), Ok(-1));
    maps.write(7, &map).unwrap();
    maps.write(3, &map).unwrap();
    assert_eq!(maps.last_id(), Ok(7));
    assert_eq!(maps.read(7), Ok(Some(map)));
    assert_eq!(maps.read(8), Ok(None));
}

#[test]
fn a_read_only_save_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let maps = AnvilMaps::new(dir.path(), VERSION).read_only(true);
    maps.write(0, &MapData::fresh("minecraft:overworld", [0, 0], 0))
        .unwrap();
    assert!(!maps.writable());
    assert_eq!(maps.read(0), Ok(None));
}

#[test]
fn a_stamped_stack_shows_its_map_and_its_mark() {
    let dir = tempfile::tempdir().unwrap();
    let maps = AnvilMaps::new(dir.path(), VERSION);
    let source = named("minecraft:filled_map", 1);
    let offered = maps.stamped(&source.kind, 1, &source, 1, Some(MapChange::Scale));
    let offered = offered.unwrap();
    assert_eq!(maps.map_id(&offered), Some(1));
    assert_eq!(maps.mark(&offered), Some(MapChange::Scale));
    let taken = maps.stamped(&source.kind, 1, &offered, 5, None).unwrap();
    assert_eq!(maps.map_id(&taken), Some(5));
    assert_eq!(maps.mark(&taken), None);
}
