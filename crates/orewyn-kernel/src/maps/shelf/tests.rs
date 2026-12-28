use super::*;
use crate::model::item::{ItemKind, MapTarget};

/// Maps in memory. A stack shows the map of its damage value, marked by its count.
#[derive(Debug, Default)]
struct Memory(Mutex<BTreeMap<i32, MapData>>);

impl MapStore for Memory {
    fn read(&self, id: i32) -> Result<Option<MapData>, String> {
        Ok(self.0.lock().unwrap().get(&id).cloned())
    }

    fn write(&self, id: i32, map: &MapData) -> Result<(), String> {
        self.0.lock().unwrap().insert(id, map.clone());
        Ok(())
    }

    fn last_id(&self) -> Result<i32, String> {
        let maps = self.0.lock().unwrap();
        Ok(maps.keys().next_back().copied().unwrap_or(-1))
    }

    fn writable(&self) -> bool {
        true
    }

    fn map_id(&self, stack: &ItemStack) -> Option<i32> {
        i32::try_from(stack.damage).ok()
    }

    fn mark(&self, stack: &ItemStack) -> Option<MapChange> {
        match stack.components.first()? {
            0 => Some(MapChange::Lock),
            _ => Some(MapChange::Scale),
        }
    }

    fn stamped(
        &self,
        kind: &Arc<ItemKind>,
        count: u8,
        _base: &ItemStack,
        id: i32,
        mark: Option<MapChange>,
    ) -> Option<ItemStack> {
        let mut stack = ItemStack::new(kind, count)?;
        stack.damage = u32::try_from(id).ok()?;
        let mark = mark.map(|m| u8::from(m == MapChange::Scale));
        stack.components = mark.into_iter().collect::<Vec<_>>().into();
        Some(stack)
    }

    fn targets(&self, _stack: &ItemStack) -> Vec<MapTarget> {
        Vec::new()
    }
}

/// A shelf with the map `id`, and a stack of `item` that shows it.
fn shelf(item: &str, id: i32, scale: u8, locked: bool) -> (MapShelf, ItemStack) {
    let mut data = MapData::fresh("minecraft:overworld", [0, 0], scale);
    data.locked = locked;
    data.colors[0] = 5;
    let store = Arc::new(Memory::default());
    store.write(id, &data).unwrap();
    let kind = Arc::new(ItemKind::plain(item, 1, 64));
    let mut stack = ItemStack::new(&kind, 1).unwrap();
    stack.damage = u32::try_from(id).unwrap();
    (MapShelf::new(store), stack)
}

#[test]
fn a_taken_offer_saves_a_new_map() {
    let (maps, source) = shelf("minecraft:filled_map", 7, 0, false);
    let offered = maps.offer(&source, MapChange::Scale).unwrap();
    let (stack, new) = maps.take(&offered, 0).unwrap();
    assert_eq!((new.from, new.id, stack.damage), (7, 8, 8));
    maps.save(&[new]).unwrap();
    let scaled = maps.store.read(8).unwrap().unwrap();
    assert_eq!((scaled.scale, scaled.colors[0]), (1, 0));
    let offered = maps.offer(&source, MapChange::Lock).unwrap();
    let (_, first) = maps.take(&offered, 0).unwrap();
    let (_, second) = maps.take(&offered, 1).unwrap();
    assert_eq!(second.id, first.id + 1);
    maps.save(&[first]).unwrap();
    let locked = maps.store.read(first.id).unwrap().unwrap();
    assert!(locked.locked);
    assert_eq!(locked.colors[0], 5);
}

#[test]
fn what_vanilla_does_not_change_is_not_offered() {
    let (maps, locked) = shelf("minecraft:filled_map", 1, 0, true);
    assert_eq!(maps.offer(&locked, MapChange::Lock), None);
    assert_eq!(maps.offer(&locked, MapChange::Scale), None);
    let (maps, full) = shelf("minecraft:filled_map", 2, MAX_SCALE, false);
    assert_eq!(maps.offer(&full, MapChange::Scale), None);
    assert!(maps.offer(&full, MapChange::Lock).is_some());
    let (maps, explorer) = shelf("minecraft:swamp_hut_map", 3, 0, false);
    assert_eq!(maps.offer(&explorer, MapChange::Scale), None);
    assert!(maps.offer(&explorer, MapChange::Lock).is_some());
    let (maps, mut missing) = shelf("minecraft:filled_map", 4, 0, false);
    missing.damage = 99;
    assert_eq!(maps.offer(&missing, MapChange::Lock), None);
}

#[test]
fn painting_reports_only_what_changed() {
    let (maps, _) = shelf("minecraft:filled_map", 0, 0, false);
    let patch = MapPatch {
        x: 10,
        z: 20,
        width: 3,
        height: 2,
        colors: vec![0, 4, 4, 0, 0, 4],
    };
    maps.paint(0, &patch);
    assert_eq!(maps.take_painted(), BTreeMap::from([(0, [11, 20, 12, 21])]));
    assert_eq!(maps.get(0).unwrap().colors[20 * SIDE + 11], 4);
    // The same pixels again change nothing, and a locked map takes none.
    maps.paint(0, &patch);
    assert!(maps.take_painted().is_empty());
    let (locked, _) = shelf("minecraft:filled_map", 0, 0, true);
    locked.paint(0, &patch);
    assert!(locked.take_painted().is_empty());
}
