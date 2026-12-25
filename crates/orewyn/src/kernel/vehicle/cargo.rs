//! The container that a chest boat or a container cart keeps in its entity data.

use crate::model::item::{ContainerData, ItemData};

/// The slots and contents that `nbt` holds.
pub(crate) fn contents(nbt: &[u8], items: &ItemData) -> ContainerData {
    let format = items.format.as_ref();
    format.map_or_else(ContainerData::default, |f| f.read(&items.table, nbt))
}

/// Keeps new contents in the data of an entity of type `entity`.
pub(crate) fn set_contents(
    nbt: &mut Vec<u8>,
    items: &ItemData,
    entity: &str,
    data: &ContainerData,
) {
    if let Some(format) = &items.format {
        *nbt = format.write(nbt, entity, data);
    }
}

/// Takes the loot table that still has to fill the slots: its name and seed.
pub(crate) fn take_loot(nbt: &mut Vec<u8>, items: &ItemData) -> Option<(String, i64)> {
    let (table, seed, rest) = items.format.as_ref()?.take_loot(nbt)?;
    *nbt = rest;
    Some((table, seed))
}
