//! The sub-predicates that test a list, or a set of names, of one component.

mod effects;

use crate::wire::{Nbt, NbtCompound};

use crate::model::item::predicate::collection::{
    Collection, Range, compound, list, number, unsigned,
};
use crate::model::item::predicate::view::ItemView;
use crate::model::item::predicate::{ItemPredicate, PredicateData, parse, sets};

/// One sub-predicate over a list.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::model::item::predicate) enum Lists {
    /// The component and the wanted enchantments: a set and a range of levels.
    Enchantments(&'static str, Vec<(Option<Vec<String>>, Option<Range>)>),
    Potion(effects::Potion),
    /// The component, and the predicate of the items in it.
    Items(&'static str, Option<Collection<ItemPredicate>>),
    Explosion(Explosion),
    Fireworks(Option<Collection<Explosion>>, Range),
    Modifiers(Option<Collection<effects::Modifier>>),
}

/// A firework explosion's shape and flags.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::model::item::predicate) struct Explosion {
    shape: Option<String>,
    twinkle: Option<bool>,
    trail: Option<bool>,
}

impl Explosion {
    fn parse(value: &Nbt) -> Result<Self, String> {
        let of = compound(value)?;
        let flag = |key| {
            let read = |v| number(v).map(|v| v != 0.0).ok_or("not a boolean");
            of.get(key).map(read).transpose()
        };
        let shape = of
            .get("shape")
            .map(|v| v.as_str().ok_or("a shape is a name"));
        Ok(Self {
            shape: shape.transpose()?.map(str::to_owned),
            twinkle: flag("has_twinkle")?,
            trail: flag("has_trail")?,
        })
    }

    fn holds(&self, explosion: &Nbt) -> bool {
        let Some(of) = explosion.as_compound() else {
            return false;
        };
        let flag = |key| of.get(key).and_then(number).unwrap_or(0.0) != 0.0;
        let shape = of.get("shape").and_then(Nbt::as_str);
        self.shape.as_deref().is_none_or(|s| shape == Some(s))
            && self.twinkle.is_none_or(|t| flag("has_twinkle") == t)
            && self.trail.is_none_or(|t| flag("has_trail") == t)
    }
}

fn enchantments(
    component: &'static str,
    value: &Nbt,
    data: &dyn PredicateData,
) -> Result<Lists, String> {
    let Nbt::List(wanted) = value else {
        return Err("enchantments are a list".to_owned());
    };
    let wanted = wanted.items().iter().map(|entry| {
        let of = compound(entry)?;
        let set = sets::field(of, "enchantments", "enchantment", data)?;
        let levels = of.get("levels").map(Range::parse).transpose()?;
        Ok::<_, String>((set, levels))
    });
    let wanted = wanted.collect::<Result<_, _>>()?;
    Ok(Lists::Enchantments(component, wanted))
}

/// A predicate of the items inside another: `{items, count, components, predicates}`.
fn inner(value: &Nbt, data: &dyn PredicateData) -> Result<ItemPredicate, String> {
    parse::inner(compound(value)?, data)
}

fn elements<P>(
    of: &NbtCompound,
    key: &str,
    element: &dyn Fn(&Nbt) -> Result<P, String>,
) -> Result<Option<Collection<P>>, String> {
    of.get(key)
        .map(|v| Collection::parse(v, element))
        .transpose()
}

impl Lists {
    /// The sub-predicate of this short name; `None` where the name is none of these.
    pub(super) fn parse(
        kind: &str,
        value: &Nbt,
        data: &dyn PredicateData,
    ) -> Result<Option<Self>, String> {
        let items = |component| {
            let of = compound(value)?;
            let items = elements(of, "items", &|v| inner(v, data))?;
            Ok::<_, String>(Self::Items(component, items))
        };
        Ok(Some(match kind {
            "enchantments" => enchantments("minecraft:enchantments", value, data)?,
            "stored_enchantments" => enchantments("minecraft:stored_enchantments", value, data)?,
            "potion_contents" => Self::Potion(effects::Potion::parse(value, data)?),
            "container" => items("minecraft:container")?,
            "bundle_contents" => items("minecraft:bundle_contents")?,
            "firework_explosion" => Self::Explosion(Explosion::parse(value)?),
            "fireworks" => {
                let of = compound(value)?;
                let explosions = elements(of, "explosions", &Explosion::parse)?;
                Self::Fireworks(explosions, Range::field(of, "flight_duration")?)
            }
            "attribute_modifiers" => {
                let of = compound(value)?;
                let modifier = |v: &Nbt| effects::Modifier::parse(v, data);
                Self::Modifiers(elements(of, "modifiers", &modifier)?)
            }
            _ => return Ok(None),
        }))
    }

    pub(super) fn holds(&self, item: &ItemView, data: &dyn PredicateData) -> bool {
        match self {
            Self::Enchantments(component, wanted) => {
                let levels = item.component(component).and_then(Nbt::as_compound);
                levels.is_some_and(|levels| {
                    wanted
                        .iter()
                        .all(|(set, range)| enchanted(levels, set.as_ref(), *range))
                })
            }
            Self::Potion(potion) => potion.holds(item, data),
            Self::Items(component, wanted) => holds_items(item, component, wanted.as_ref(), data),
            Self::Explosion(wanted) => item
                .component("minecraft:firework_explosion")
                .is_some_and(|e| wanted.holds(e)),
            Self::Fireworks(wanted, flight) => holds_fireworks(item, wanted.as_ref(), *flight),
            Self::Modifiers(wanted) => {
                let held = item.component("minecraft:attribute_modifiers");
                let Some(Nbt::List(held)) = held else {
                    return false;
                };
                wanted
                    .as_ref()
                    .is_none_or(|w| w.holds(held.items(), &|m, entry| m.holds(entry)))
            }
        }
    }
}

fn enchanted(levels: &NbtCompound, set: Option<&Vec<String>>, range: Option<Range>) -> bool {
    let fits = |level: &Nbt| range.is_none_or(|r| number(level).is_some_and(|l| r.holds_number(l)));
    match set {
        Some(set) => set.iter().any(|id| levels.get(id).is_some_and(fits)),
        None if range.is_some() => levels.iter().any(|(_, level)| fits(level)),
        None => !levels.is_empty(),
    }
}

fn holds_items(
    item: &ItemView,
    component: &str,
    wanted: Option<&Collection<ItemPredicate>>,
    data: &dyn PredicateData,
) -> bool {
    let Some(Nbt::List(held)) = item.component(component) else {
        return false;
    };
    // A container keeps each stack with its slot, a bundle only the stacks.
    let stacks = held.items().iter().filter_map(|entry| {
        let slotted = entry.as_compound().and_then(|c| c.get("item"));
        ItemView::stored(slotted.unwrap_or(entry), data)
    });
    let stacks: Vec<ItemView> = stacks.collect();
    wanted.is_none_or(|w| w.holds(&stacks, &|p, stack| p.matches(stack, data)))
}

fn holds_fireworks(item: &ItemView, wanted: Option<&Collection<Explosion>>, flight: Range) -> bool {
    let held = item
        .component("minecraft:fireworks")
        .and_then(Nbt::as_compound);
    held.is_some_and(|held| {
        let explosions = list(held, "explosions").unwrap_or_default();
        let duration = held.get("flight_duration").and_then(unsigned);
        flight.holds_number(duration.unwrap_or(0.0))
            && wanted.is_none_or(|w| w.holds(explosions, &|e, x| e.holds(x)))
    })
}
