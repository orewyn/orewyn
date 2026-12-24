//! The components that vanilla stores as a map, or in a layout of their own.

use crate::protocol::generated::types::{
    BlockPredicate, EnchantmentLevel, ItemStackTemplate, StringPair,
};
use crate::protocol::{BoundedString, Nbt, NbtCompound, NbtList, PrefixedVec, VarInt};

use super::super::form::{Form, Std, Stored};
use super::super::registries::Registries;
use super::super::values::{Each, entries};

/// `{enchantment: level}`.
pub(super) struct Levels;

/// The list of levels of a stack.
pub(super) type Enchantments = PrefixedVec<EnchantmentLevel>;

impl Form<Enchantments> for Levels {
    fn load(&self, nbt: &Nbt, regs: &Registries) -> Option<Enchantments> {
        let levels = nbt
            .as_compound()?
            .iter()
            .map(|(name, level)| {
                Some(EnchantmentLevel {
                    enchantment: VarInt(regs.id("enchantment", name)?),
                    level: VarInt::load(level, regs)?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        PrefixedVec::new(levels).ok()
    }

    fn save(&self, levels: &Enchantments, regs: &Registries) -> Option<Nbt> {
        let mut out = NbtCompound::new();
        for l in levels.iter() {
            let name = regs.name("enchantment", l.enchantment.0)?;
            out.insert(name, Nbt::Int(l.level.0));
        }
        Some(Nbt::Compound(out))
    }
}

/// `{property: value}`.
pub(super) struct BlockState;

impl Form<PrefixedVec<StringPair>> for BlockState {
    fn load(&self, nbt: &Nbt, regs: &Registries) -> Option<PrefixedVec<StringPair>> {
        let pairs = nbt
            .as_compound()?
            .iter()
            .map(|(key, value)| {
                Some(StringPair {
                    key: BoundedString::new(key).ok()?,
                    value: Stored::load(value, regs)?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        PrefixedVec::new(pairs).ok()
    }

    fn save(&self, pairs: &PrefixedVec<StringPair>, _: &Registries) -> Option<Nbt> {
        let mut out = NbtCompound::new();
        for p in pairs.iter() {
            out.insert(p.key.as_str(), Nbt::String(p.value.as_str().to_owned()));
        }
        Some(Nbt::Compound(out))
    }
}

/// The slots of the `container` component: `[{slot, item}]`, without the empty ones.
pub(super) struct Contents;

/// One entry for each slot up to the last full one.
type Slots = PrefixedVec<Option<ItemStackTemplate>, 256>;

impl Form<Slots> for Contents {
    fn load(&self, nbt: &Nbt, regs: &Registries) -> Option<Slots> {
        let mut slots: Vec<Option<ItemStackTemplate>> = Vec::new();
        for entry in entries(nbt)? {
            let entry = entry.as_compound()?;
            let at = usize::try_from(i32::load(entry.get("slot")?, regs)?).ok()?;
            if at >= 256 {
                return None;
            }
            let item = ItemStackTemplate::load(entry.get("item")?, regs)?;
            slots.resize(slots.len().max(at + 1), None);
            *slots.get_mut(at)? = Some(item);
        }
        PrefixedVec::new(slots).ok()
    }

    fn save(&self, slots: &Slots, regs: &Registries) -> Option<Nbt> {
        let entries = slots
            .iter()
            .enumerate()
            .filter_map(|(at, item)| Some((at, item.as_ref()?)))
            .map(|(at, item)| {
                let entry = NbtCompound::new()
                    .with("slot", Nbt::Int(i32::try_from(at).ok()?))
                    .with("item", item.save(regs)?);
                Some(Nbt::Compound(entry))
            })
            .collect::<Option<Vec<_>>>()?;
        NbtList::new(entries).ok().map(Nbt::List)
    }
}

/// A list under one key, which is left out when the list is empty.
pub(super) struct Listed(pub &'static str);

impl<T: Stored, const MAX: usize> Form<PrefixedVec<T, MAX>> for Listed {
    fn load(&self, nbt: &Nbt, regs: &Registries) -> Option<PrefixedVec<T, MAX>> {
        match nbt.as_compound()?.get(self.0) {
            Some(list) => Each(Std).load(list, regs),
            None => Some(PrefixedVec::default()),
        }
    }

    fn save(&self, value: &PrefixedVec<T, MAX>, regs: &Registries) -> Option<Nbt> {
        let mut out = NbtCompound::new();
        if !value.is_empty() {
            out.insert(self.0, Each(Std).save(value, regs)?);
        }
        Some(Nbt::Compound(out))
    }
}

/// The block predicates of `can_break` and `can_place_on`: one alone, or a list.
pub(super) struct Compact;

impl Form<PrefixedVec<BlockPredicate>> for Compact {
    fn load(&self, nbt: &Nbt, regs: &Registries) -> Option<PrefixedVec<BlockPredicate>> {
        match nbt.as_compound() {
            Some(_) => PrefixedVec::new(vec![Stored::load(nbt, regs)?]).ok(),
            None => Each(Std).load(nbt, regs),
        }
    }

    fn save(&self, value: &PrefixedVec<BlockPredicate>, regs: &Registries) -> Option<Nbt> {
        match &**value {
            [one] => one.save(regs),
            _ => Each(Std).save(value, regs),
        }
    }
}

/// A value that vanilla stores by name and sends as its own number.
pub(super) struct Named(pub &'static [(&'static str, i32)]);

impl Form<VarInt> for Named {
    fn load(&self, nbt: &Nbt, _: &Registries) -> Option<VarInt> {
        let name = nbt.as_str()?;
        let found = self.0.iter().find(|(n, _)| *n == name)?;
        Some(VarInt(found.1))
    }

    fn save(&self, value: &VarInt, _: &Registries) -> Option<Nbt> {
        let found = self.0.iter().find(|(_, id)| *id == value.0)?;
        Some(Nbt::String(found.0.to_owned()))
    }
}

pub(super) const PARROTS: &[(&str, i32)] = &[
    ("red_blue", 0),
    ("blue", 1),
    ("green", 2),
    ("yellow_blue", 3),
    ("gray", 4),
];
pub(super) const RABBITS: &[(&str, i32)] = &[
    ("brown", 0),
    ("white", 1),
    ("black", 2),
    ("white_splotched", 3),
    ("gold", 4),
    ("salt", 5),
    ("evil", 99),
];
pub(super) const HORSES: &[(&str, i32)] = &[
    ("white", 0),
    ("creamy", 1),
    ("chestnut", 2),
    ("brown", 3),
    ("black", 4),
    ("gray", 5),
    ("dark_brown", 6),
];
pub(super) const LLAMAS: &[(&str, i32)] = &[("creamy", 0), ("white", 1), ("brown", 2), ("gray", 3)];
pub(super) const AXOLOTLS: &[(&str, i32)] = &[
    ("lucy", 0),
    ("wild", 1),
    ("gold", 2),
    ("cyan", 3),
    ("blue", 4),
];
/// A pattern's number is its body (0 small, 1 large) and, above it, its place on that body.
pub(super) const FISH: &[(&str, i32)] = &[
    ("kob", 0),
    ("sunstreak", 0x100),
    ("snooper", 0x200),
    ("dasher", 0x300),
    ("brinely", 0x400),
    ("spotty", 0x500),
    ("flopper", 1),
    ("stripey", 0x101),
    ("glitter", 0x201),
    ("blockfish", 0x301),
    ("betty", 0x401),
    ("clayfish", 0x501),
];
