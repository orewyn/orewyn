//! What an item says of the entity that it becomes.

use super::ItemStack;
use crate::wire::{Nbt, NbtCompound, encode_to_vec, snbt};

/// The `entity_data` of a spawn egg or an armour stand, with the item's custom name as the
/// entity's.
#[derive(Debug)]
pub struct ItemEntity {
    /// The entity as network NBT.
    pub nbt: Vec<u8>,
    /// The type that it names, without `minecraft:`.
    pub kind: Option<String>,
    /// Whether it has a custom name.
    pub named: bool,
}

/// The data that `summon` gives an entity.
#[derive(Debug, Clone)]
pub struct SummonData {
    /// The data as network NBT.
    pub nbt: Vec<u8>,
    /// It is a skeleton horse that waits for a player, as `SkeletonTrap`.
    pub trap: bool,
    /// The ticks of its life, as `Age`: below 0 it is a baby.
    pub age: Option<i32>,
    /// It is a baby zombie, as `IsBaby`.
    pub baby: bool,
    /// It is a zombie that breaks doors, as `CanBreakDoors`.
    pub breaks_doors: bool,
    /// The ticks for which it is in love, as `InLove`.
    pub love: u16,
    /// Who tamed it and whether it sits, as `Owner` and `Sitting`. An ocelot that trusts, as
    /// `Trusting`, has the nil UUID and does not sit.
    pub tame: Option<([u8; 16], bool)>,
}

impl SummonData {
    /// The data of its SNBT `text`; `None` for text that is no compound.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Some(Self::of(&snbt::parse(text).ok()?))
    }

    /// The data of network NBT that is exactly one compound.
    #[must_use]
    pub fn decode(mut bytes: &[u8]) -> Option<Self> {
        let data = NbtCompound::decode_stored(&mut bytes).ok()?;
        bytes.is_empty().then(|| Self::of(&data))
    }

    /// What the entity NBT `data` says.
    #[must_use]
    pub fn of(data: &NbtCompound) -> Self {
        Self {
            trap: data.get("SkeletonTrap") == Some(&Nbt::Byte(1)),
            age: match data.get("Age") {
                Some(&Nbt::Int(age)) => Some(age),
                _ => None,
            },
            baby: data.get("IsBaby") == Some(&Nbt::Byte(1)),
            breaks_doors: data.get("CanBreakDoors") == Some(&Nbt::Byte(1)),
            love: match data.get("InLove") {
                Some(&Nbt::Int(love)) => u16::try_from(love).unwrap_or_default(),
                _ => 0,
            },
            tame: tame_of(data),
            nbt: encode_to_vec(data),
        }
    }
}

fn tame_of(data: &NbtCompound) -> Option<([u8; 16], bool)> {
    if data.get("Trusting") == Some(&Nbt::Byte(1)) {
        return Some(([0; 16], false));
    }
    let Some(Nbt::IntArray(parts)) = data.get("Owner") else {
        return None;
    };
    let mut owner = [0; 16];
    if parts.len() != 4 {
        return None;
    }
    for (out, part) in owner.as_chunks_mut::<4>().0.iter_mut().zip(parts) {
        *out = part.to_be_bytes();
    }
    Some((owner, data.get("Sitting") == Some(&Nbt::Byte(1))))
}

/// A type without `minecraft:`.
fn unprefixed(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

impl ItemStack {
    fn component(&self, key: &str) -> Option<Nbt> {
        let components = NbtCompound::decode_stored(&mut &*self.components).ok()?;
        components.get(key).cloned()
    }

    /// What the item says of its entity; `None` if it has neither data nor a name.
    pub fn entity_data(&self) -> Option<ItemEntity> {
        let data = self.component("minecraft:entity_data");
        let name = self.component("minecraft:custom_name");
        if data.is_none() && name.is_none() {
            return None;
        }
        let mut entity = data
            .and_then(|d| d.as_compound().cloned())
            .unwrap_or_default();
        if let Some(name) = name {
            entity.insert("CustomName", name);
        }
        let id = entity.get("id").and_then(Nbt::as_str);
        Some(ItemEntity {
            kind: id.map(|id| unprefixed(id).to_owned()),
            named: entity.get("CustomName").is_some(),
            nbt: encode_to_vec(&entity),
        })
    }

    /// The entity NBT that the item gives an entity of the type `kind`: its custom name,
    /// and over that its `entity_data` if that is for this type, as vanilla. `None` if it
    /// says nothing.
    #[must_use]
    pub fn data_for(&self, kind: &str) -> Option<Vec<u8>> {
        let mut entity = NbtCompound::new();
        if let Some(name) = self.component("minecraft:custom_name") {
            entity.insert("CustomName", name);
        }
        let data = self.component("minecraft:entity_data");
        let data = data.as_ref().and_then(Nbt::as_compound).filter(|data| {
            let id = data.get("id").and_then(Nbt::as_str);
            id.is_some_and(|id| unprefixed(id) == unprefixed(kind))
        });
        for (key, value) in data.into_iter().flat_map(NbtCompound::iter) {
            entity.insert(key.to_owned(), value.clone());
        }
        (!entity.is_empty()).then(|| encode_to_vec(&entity))
    }

    /// The same stack with `name` as its custom name.
    #[must_use]
    pub fn with_custom_name(mut self, name: &CustomName) -> Self {
        let mut components = NbtCompound::decode_stored(&mut &*self.components).unwrap_or_default();
        components.insert("minecraft:custom_name", name.0.clone());
        self.components = encode_to_vec(&components).into();
        self
    }

    /// The name that the item gives what it names.
    pub fn custom_name(&self) -> Option<CustomName> {
        self.component("minecraft:custom_name").map(CustomName)
    }

    /// The entity NBT of the chick that this egg hatches, unless it is a temperate one.
    #[must_use]
    pub fn chick_data(&self) -> Option<Vec<u8>> {
        let variant = match self.component("minecraft:chicken/variant") {
            Some(named) => named.as_str()?.to_owned(),
            None => match &*self.kind.name {
                "minecraft:blue_egg" => "minecraft:cold".to_owned(),
                "minecraft:brown_egg" => "minecraft:warm".to_owned(),
                _ => return None,
            },
        };
        let entity = NbtCompound::new().with("variant", Nbt::String(variant.clone()));
        (variant != "minecraft:temperate").then(|| encode_to_vec(&entity))
    }
}

/// A custom name, as an item and an entity store it.
#[derive(Debug, Clone)]
pub struct CustomName(Nbt);

impl CustomName {
    /// The name in the entity NBT `nbt`.
    pub fn of_entity(nbt: &[u8]) -> Option<Self> {
        let entity = NbtCompound::decode_stored(&mut &*nbt).ok()?;
        entity.get("CustomName").cloned().map(Self)
    }

    /// The entity NBT `nbt`, or a new one if it is empty, with this name; `None` if `nbt`
    /// cannot be read.
    #[must_use]
    pub fn on_entity(&self, nbt: &[u8]) -> Option<Vec<u8>> {
        let mut entity = if nbt.is_empty() {
            NbtCompound::new()
        } else {
            NbtCompound::decode_stored(&mut &*nbt).ok()?
        };
        entity.insert("CustomName", self.0.clone());
        Some(encode_to_vec(&entity))
    }
}

/// Whether the entity NBT `nbt` sets the flag `key`.
#[must_use]
pub fn has_flag(nbt: &[u8], key: &str) -> bool {
    let entity = NbtCompound::decode_stored(&mut &*nbt);
    !nbt.is_empty() && entity.is_ok_and(|e| e.get(key) == Some(&Nbt::Byte(1)))
}

/// The stored NBT of an entity that sets nothing but the flag `key`.
#[must_use]
pub fn flag_nbt(key: &str) -> Vec<u8> {
    encode_to_vec(&NbtCompound::new().with(key, Nbt::Byte(1)))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::model::item::ItemKind;

    fn cart(data_of: &str) -> ItemStack {
        let data = NbtCompound::new()
            .with("id", Nbt::String(data_of.into()))
            .with("CustomName", Nbt::String("Data".into()));
        let components = NbtCompound::new()
            .with("minecraft:custom_name", Nbt::String("Item".into()))
            .with("minecraft:entity_data", Nbt::Compound(data));
        ItemStack {
            kind: Arc::new(ItemKind::plain("minecraft:minecart", 1, 1)),
            count: 1,
            damage: 0,
            components: encode_to_vec(&components).into(),
        }
    }

    fn name(stack: &ItemStack) -> Option<String> {
        let nbt = stack.data_for("minecraft:minecart")?;
        let entity = NbtCompound::decode_stored(&mut &*nbt).ok()?;
        entity
            .get("CustomName")
            .and_then(Nbt::as_str)
            .map(str::to_owned)
    }

    #[test]
    fn entity_data_counts_only_for_its_type() {
        assert_eq!(name(&cart("minecart")).as_deref(), Some("Data"));
        assert_eq!(name(&cart("minecraft:pig")).as_deref(), Some("Item"));
    }
}
