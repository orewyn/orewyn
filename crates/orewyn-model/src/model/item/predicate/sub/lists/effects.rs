//! `potion_contents` and `attribute_modifiers`.

use std::collections::BTreeMap;

use crate::model::identifier::full_id;
use crate::wire::{Nbt, NbtCompound};

use crate::model::item::predicate::collection::{
    Collection, Range, compound, list, number, unsigned,
};
use crate::model::item::predicate::view::ItemView;
use crate::model::item::predicate::{PredicateData, sets};

/// What an effect has to be.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Effect {
    amplifier: Range,
    duration: Range,
    ambient: Option<bool>,
    visible: Option<bool>,
}

/// An element predicate of `effects`: by effect ID.
type Effects = BTreeMap<String, Effect>;

/// The potion and its effects.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::model::item::predicate) struct Potion {
    potions: Option<Vec<String>>,
    effects: Option<Collection<Effects>>,
}

fn flag(of: &NbtCompound, key: &str) -> Result<Option<bool>, String> {
    let read = |v| {
        number(v)
            .map(|v| v != 0.0)
            .ok_or_else(|| "not a boolean".to_owned())
    };
    of.get(key).map(read).transpose()
}

fn effects(value: &Nbt, data: &dyn PredicateData) -> Result<Effects, String> {
    compound(value)?
        .iter()
        .map(|(name, wanted)| {
            let name = full_id(name);
            if !data.exists("mob_effect", &name) {
                return Err(format!("Unknown effect '{name}'"));
            }
            let of = compound(wanted)?;
            let effect = Effect {
                amplifier: Range::field(of, "amplifier")?,
                duration: Range::field(of, "duration")?,
                ambient: flag(of, "ambient")?,
                visible: flag(of, "visible")?,
            };
            Ok((name, effect))
        })
        .collect()
}

impl Effect {
    /// Whether a stored effect instance passes.
    fn holds(&self, held: &NbtCompound) -> bool {
        let value = |key| held.get(key).and_then(number);
        self.amplifier
            .holds_number(held.get("amplifier").and_then(unsigned).unwrap_or(0.0))
            && self.duration.holds_number(value("duration").unwrap_or(0.0))
            && self
                .ambient
                .is_none_or(|a| (value("ambient").unwrap_or(0.0) != 0.0) == a)
            && self
                .visible
                .is_none_or(|v| (value("show_particles").unwrap_or(1.0) != 0.0) == v)
    }
}

/// The ID and the instance of a stored effect.
fn instance(effect: &Nbt) -> Option<(String, &NbtCompound)> {
    let effect = effect.as_compound()?;
    Some((full_id(effect.get("id")?.as_str()?), effect))
}

impl Potion {
    pub(super) fn parse(value: &Nbt, data: &dyn PredicateData) -> Result<Self, String> {
        let of = compound(value)?;
        let element = |v: &Nbt| effects(v, data);
        let effects = of.get("effects").map(|v| Collection::parse(v, &element));
        Ok(Self {
            potions: sets::field(of, "potions", "potion", data)?,
            effects: effects.transpose()?,
        })
    }

    pub(super) fn holds(&self, item: &ItemView, data: &dyn PredicateData) -> bool {
        let held = item.component("minecraft:potion_contents");
        let Some(held) = held.and_then(Nbt::as_compound) else {
            return false;
        };
        let potion = held.get("potion").and_then(Nbt::as_str).map(full_id);
        if self.potions.is_some() && !sets::holds(self.potions.as_ref(), held.get("potion")) {
            return false;
        }
        self.effects.as_ref().is_none_or(|wanted| {
            let mut all = potion.map_or_else(Vec::new, |p| data.potion_effects(&p));
            all.extend(list(held, "custom_effects").unwrap_or_default().to_vec());
            let all: Vec<_> = all.iter().filter_map(instance).collect();
            wanted.holds(&all, &|by_id, (id, effect)| {
                by_id.get(id).is_some_and(|wanted| wanted.holds(effect))
            })
        })
    }
}

/// What an attribute modifier has to be.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::model::item::predicate) struct Modifier {
    attributes: Option<Vec<String>>,
    id: Option<String>,
    amount: Range,
    operation: Option<String>,
    slot: Option<String>,
}

impl Modifier {
    pub(super) fn parse(value: &Nbt, data: &dyn PredicateData) -> Result<Self, String> {
        let of = compound(value)?;
        let name = |key: &str| {
            let read = |v: &Nbt| {
                v.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| "not a name".to_owned())
            };
            of.get(key).map(read).transpose()
        };
        Ok(Self {
            attributes: sets::field(of, "attribute", "attribute", data)?,
            id: name("id")?.map(|id| full_id(&id)),
            amount: Range::field(of, "amount")?,
            operation: name("operation")?,
            slot: name("slot")?,
        })
    }

    pub(super) fn holds(&self, entry: &Nbt) -> bool {
        let Some(entry) = entry.as_compound() else {
            return false;
        };
        let text = |key| entry.get(key).and_then(Nbt::as_str);
        let amount = entry.get("amount").and_then(number).unwrap_or(0.0);
        sets::holds(self.attributes.as_ref(), entry.get("type"))
            && self
                .id
                .as_deref()
                .is_none_or(|id| text("id").map(full_id).as_deref() == Some(id))
            && self.amount.holds_number(amount)
            && self
                .operation
                .as_deref()
                .is_none_or(|o| text("operation") == Some(o))
            && self
                .slot
                .as_deref()
                .is_none_or(|s| text("slot").unwrap_or("any") == s)
    }
}
