//! What a container block entity holds, read and written.

use super::cooking::{TIMERS, read_campfire, read_used, write_cooking};
use super::crafter::{DISABLED, read_disabled, write_disabled};
use super::stack::int;
use super::{beacon, brewing, decode, display};
use crate::model::item::{ContainerData, FurnaceTimes, ItemTable};
use crate::wire::{Encode, Nbt};

pub(super) fn read(table: &ItemTable, nbt: &[u8]) -> ContainerData {
    let c = decode(nbt);
    let [lit, lit_total, cooked, cook_total] =
        TIMERS.map(|k| u16::try_from(int(c.get(k)).unwrap_or(0)).unwrap_or(0));
    ContainerData {
        items: display::read_items(table, &c),
        furnace: FurnaceTimes {
            lit,
            lit_total,
            cooked,
            cook_total,
        },
        brewing: brewing::read(&c),
        recipes_used: read_used(&c),
        campfire: read_campfire(&c),
        disabled: read_disabled(c.get(DISABLED)),
        beacon: beacon::read(&c),
        song_ticks: display::read_song_ticks(&c),
        page: display::read_page(&c),
    }
}

pub(super) fn write(old: &[u8], block_entity: &str, data: &ContainerData) -> Vec<u8> {
    let mut c = decode(old);
    c.insert("id", Nbt::String(block_entity.to_owned()));
    // A beacon keeps no stacks: vanilla writes no list for it.
    if block_entity == beacon::ID {
        beacon::write(&mut c, data.beacon.unwrap_or_default());
    } else if block_entity != "minecraft:conduit" {
        display::write_items(&mut c, block_entity, data);
    }
    write_cooking(&mut c, block_entity, data);
    brewing::write(&mut c, block_entity, data);
    write_disabled(&mut c, block_entity, data.disabled);
    display::write_song_ticks(&mut c, block_entity, data.song_ticks);
    display::write_page(&mut c, block_entity, data);
    let mut out = Vec::new();
    c.encode(&mut out);
    out
}
