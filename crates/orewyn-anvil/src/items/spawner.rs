//! What a spawn egg writes into a spawner's block entity, as vanilla does.

use super::{VanillaContainers, decode};
use crate::model::item::SpawnerFormat;
use crate::wire::{Nbt, NbtCompound, encode_to_vec};

const NEXT: &str = "SpawnData";
const ENTITY: &str = "entity";
const ID: &str = "id";

impl SpawnerFormat for VanillaContainers {
    fn with_spawner_mob(&self, nbt: &[u8], kind: &str) -> Vec<u8> {
        let mut c = decode(nbt);
        let part = |of: &NbtCompound, key: &str| {
            let found = of.get(key).and_then(Nbt::as_compound);
            found.cloned().unwrap_or_default()
        };
        let mut data = part(&c, NEXT);
        let mut entity = part(&data, ENTITY);
        entity.insert(ID, Nbt::String(kind.to_owned()));
        data.insert(ENTITY, Nbt::Compound(entity));
        c.insert(NEXT, Nbt::Compound(data));
        encode_to_vec(&c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spawn_egg_names_the_next_mob() {
        let named = VanillaContainers.with_spawner_mob(&[], "minecraft:cow");
        let read = decode(&named);
        let data = read.get(NEXT).and_then(Nbt::as_compound);
        let entity = data.and_then(|d| d.get(ENTITY)).and_then(Nbt::as_compound);
        let id = entity.and_then(|e| e.get(ID));
        assert_eq!(id, Some(&Nbt::String("minecraft:cow".to_owned())));
    }
}
