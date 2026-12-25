//! The `bees` of a hive's block entity, as `BeehiveBlockEntity` of 26.4.1 writes them.

use orewyn_shared::world::SavedEntity;

use super::{VanillaContainers, decode, int};
use crate::model::item::{HiveFormat, Occupant};
use crate::storage::anvil::convert::entities::compound;
use crate::wire::{Encode, Nbt, NbtCompound, NbtList};

const BEES: &str = "bees";
const ENTITY: &str = "entity_data";
const TICKS: &str = "ticks_in_hive";
const MIN_TICKS: &str = "min_ticks_in_hive";
const NECTAR: &str = "HasNectar";

fn encoded(c: &NbtCompound) -> Vec<u8> {
    let mut out = Vec::new();
    c.encode(&mut out);
    out
}

fn occupant(c: &NbtCompound) -> Option<Occupant> {
    let number = |key| u32::try_from(int(c.get(key)).unwrap_or(0)).unwrap_or(0);
    Some(Occupant {
        bee: encoded(c.get(ENTITY)?.as_compound()?),
        ticks: number(TICKS),
        min_ticks: number(MIN_TICKS),
    })
}

fn compound_of(o: &Occupant) -> Nbt {
    let number = |v: u32| Nbt::Int(i32::try_from(v).unwrap_or(i32::MAX));
    Nbt::Compound(
        NbtCompound::new()
            .with(ENTITY, Nbt::Compound(decode(&o.bee)))
            .with(TICKS, number(o.ticks))
            .with(MIN_TICKS, number(o.min_ticks)),
    )
}

impl HiveFormat for VanillaContainers {
    fn occupants(&self, nbt: &[u8]) -> Vec<Occupant> {
        match decode(nbt).get(BEES) {
            Some(Nbt::List(list)) => list
                .items()
                .iter()
                .filter_map(|b| occupant(b.as_compound()?))
                .collect(),
            _ => Vec::new(),
        }
    }

    fn keeps_bees(&self, components: &[u8]) -> bool {
        matches!(decode(components).get("minecraft:bees"), Some(Nbt::List(list)) if !list.items().is_empty())
    }

    fn with_occupants(&self, old: &[u8], occupants: &[Occupant]) -> Vec<u8> {
        let mut c = decode(old);
        // All entries are compounds, so the list is never mixed.
        let list = NbtList::new(occupants.iter().map(compound_of).collect()).unwrap_or_default();
        c.insert(BEES, Nbt::List(list));
        encoded(&c)
    }

    fn stow_bee(&self, bee: &SavedEntity, nectar: bool) -> Option<Vec<u8>> {
        let mut c = compound::write(bee, "a bee in a hive")
            .inspect_err(|e| tracing::error!(exception.message = %e, "a bee was not stored"))
            .ok()?;
        c.insert(NECTAR, Nbt::Byte(i8::from(nectar)));
        Some(encoded(&c))
    }

    fn unstow_bee(
        &self,
        bee: &[u8],
        position: [f64; 3],
        uuid: [u8; 16],
    ) -> Option<(SavedEntity, bool)> {
        let mut c = decode(bee);
        let nectar = matches!(c.get(NECTAR), Some(Nbt::Byte(1)));
        // Where it was is where it went in; a generated bee has neither place nor UUID.
        let at = position.iter().map(|&v| Nbt::Double(v)).collect();
        c.insert("Pos", Nbt::List(NbtList::new(at).ok()?));
        let parts = uuid.as_chunks::<4>().0.iter();
        c.insert(
            "UUID",
            Nbt::IntArray(parts.map(|p| i32::from_be_bytes(*p)).collect()),
        );
        c.remove("Motion");
        // What was read is not what is written back.
        let mut saved = compound::read(&c)?;
        saved.position = position;
        saved.motion = [0.0; 3];
        Some((saved, nectar))
    }
}
