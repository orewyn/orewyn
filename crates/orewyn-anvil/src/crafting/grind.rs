//! What a grindstone makes, as vanilla does: an item loses every enchantment but its curses, and
//! two of one kind become one with their durability added.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::model::item::{Grinding, ItemKind, ItemStack, Made, SpecialRecipe};
use crate::wire::{Nbt, NbtCompound};

use super::copies::CURSES;
use super::stack::{components, number, with};

const ENCHANTMENTS: &str = "minecraft:enchantments";
const STORED: &str = "minecraft:stored_enchantments";
const REPAIR_COST: &str = "minecraft:repair_cost";

/// The grindstone.
#[derive(Debug, Default)]
pub struct Grind {
    /// The plain book, which an enchanted book becomes without enchantments.
    pub book: Option<Arc<ItemKind>>,
    /// The lowest cost of each enchantment at its first level, and what a level adds.
    pub costs: BTreeMap<String, (i32, i32)>,
}

/// The component that holds the enchantments of a stack.
pub(crate) fn held_in(stack: &ItemStack) -> &'static str {
    if stack.kind.name == "minecraft:enchanted_book" {
        STORED
    } else {
        ENCHANTMENTS
    }
}

fn enchantments(stack: &ItemStack) -> Vec<(String, i32)> {
    let components = components(stack);
    let levels = components.get(held_in(stack)).and_then(Nbt::as_compound);
    let levels = levels.into_iter().flat_map(NbtCompound::iter);
    levels
        .filter_map(|(id, level)| Some((id.to_owned(), number(Some(level))?)))
        .collect()
}

fn wears(stack: &ItemStack) -> bool {
    stack.kind.max_damage > 0 && components(stack).get("minecraft:unbreakable").is_none()
}

/// `stack` with only the curses of `levels`, and the cost of repair that those leave.
fn keep_curses(
    stack: &ItemStack,
    kind: &Arc<ItemKind>,
    levels: &[(String, i32)],
) -> Option<ItemStack> {
    let mut map = NbtCompound::new();
    let mut cost: i32 = 0;
    for (id, level) in levels.iter().filter(|l| CURSES.contains(&l.0.as_str())) {
        map.insert(id.as_str(), Nbt::Int(*level));
        cost = cost.saturating_mul(2).saturating_add(1);
    }
    let mut kept = NbtCompound::new();
    let held = held_in(stack);
    for (key, value) in components(stack).iter() {
        if key != held && key != REPAIR_COST {
            kept.insert(key, value.clone());
        }
    }
    if cost > 0 {
        kept.insert(held, Nbt::Compound(map));
        kept.insert(REPAIR_COST, Nbt::Int(cost));
    }
    with(kind, stack.count, stack.damage, &kept)
}

impl Grind {
    fn strip(&self, stack: &ItemStack, levels: &[(String, i32)]) -> Option<ItemStack> {
        let cursed = levels.iter().any(|l| CURSES.contains(&l.0.as_str()));
        let kind = match &self.book {
            Some(book) if held_in(stack) == STORED && !cursed => book,
            _ => &stack.kind,
        };
        keep_curses(stack, kind, levels)
    }

    fn merge(&self, top: &ItemStack, bottom: &ItemStack) -> Option<ItemStack> {
        if top.kind.id != bottom.kind.id {
            return None;
        }
        let mut merged = top.clone();
        if wears(top) {
            let max = top.kind.max_damage;
            let left = |s: &ItemStack| max.saturating_sub(s.damage);
            let remaining = left(top) + left(bottom) + max * 5 / 100;
            merged.damage = max.saturating_sub(remaining);
        } else if top.kind.max_stack < 2 || top != bottom {
            return None;
        } else {
            merged.count = 2;
        }
        // The curses of the second join those of the first.
        let mut levels = enchantments(top);
        for (id, level) in enchantments(bottom) {
            match levels.iter_mut().find(|l| l.0 == id) {
                Some(have) if !CURSES.contains(&id.as_str()) => have.1 = have.1.max(level),
                Some(_) => {}
                None => levels.push((id, level)),
            }
        }
        self.strip(&merged, &levels)
    }
}

impl SpecialRecipe for Grind {
    fn craft(&self, grid: &[Option<&ItemStack>], _width: usize) -> Option<Made> {
        let inputs: Vec<&ItemStack> = grid.iter().filter_map(|s| *s).collect();
        if inputs.iter().any(|s| s.count > 1) {
            return None;
        }
        let made = match *inputs.as_slice() {
            [one] => {
                let levels = enchantments(one);
                if levels.is_empty() {
                    return None;
                }
                self.strip(one, &levels)
            }
            [top, bottom] => self.merge(top, bottom),
            _ => None,
        };
        made.map(Made::from)
    }
}

/// Which items fit a grindstone, as the client has it.
fn fits(stack: &ItemStack) -> bool {
    wears(stack) || !enchantments(stack).is_empty()
}

/// The slots of a grindstone with no rule, for an instance with `vanilla:crafting` off: it
/// takes what a client puts in and makes nothing.
#[derive(Debug)]
pub struct BareGrind;

impl SpecialRecipe for BareGrind {
    fn craft(&self, _grid: &[Option<&ItemStack>], _width: usize) -> Option<Made> {
        None
    }
}

impl Grinding for BareGrind {
    fn takes(&self, stack: &ItemStack) -> bool {
        fits(stack)
    }

    fn experience(&self, _grid: &[Option<&ItemStack>]) -> u32 {
        0
    }
}

impl Grinding for Grind {
    fn takes(&self, stack: &ItemStack) -> bool {
        fits(stack)
    }

    fn experience(&self, grid: &[Option<&ItemStack>]) -> u32 {
        let worth: i32 = grid
            .iter()
            .filter_map(|s| *s)
            .flat_map(enchantments)
            .filter(|(id, _)| !CURSES.contains(&id.as_str()))
            .filter_map(|(id, level)| {
                let (base, per_level) = self.costs.get(&id)?;
                Some(base + per_level * (level - 1))
            })
            .sum();
        u32::try_from(worth).unwrap_or(0).div_ceil(2)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test")]

    use super::*;

    fn enchanted(kind: &Arc<ItemKind>, component: &str, ids: &[&str]) -> ItemStack {
        let mut map = NbtCompound::new();
        for id in ids {
            map.insert(*id, Nbt::Int(1));
        }
        let kept = NbtCompound::new().with(component, Nbt::Compound(map));
        with(kind, 1, 0, &kept).unwrap()
    }

    #[test]
    fn curses_stay_and_raise_the_cost_of_repair() {
        let book = Arc::new(ItemKind::plain("minecraft:book", 1, 64));
        let stored = Arc::new(ItemKind::plain("minecraft:enchanted_book", 2, 1));
        let grind = Grind {
            book: Some(Arc::clone(&book)),
            ..Grind::default()
        };
        let cursed = [
            "minecraft:binding_curse",
            "minecraft:sharpness",
            "minecraft:vanishing_curse",
        ];
        let input = enchanted(&stored, STORED, &cursed);
        let made = grind.craft(&[Some(&input), None], 2).unwrap().stack;
        let kept = enchantments(&made);
        assert_eq!(kept.len(), 2);
        assert_eq!(made.kind, stored);
        assert_eq!(number(components(&made).get(REPAIR_COST)), Some(3));

        // Without a curse an enchanted book is a plain book again.
        let input = enchanted(&stored, STORED, &["minecraft:sharpness"]);
        let made = grind.craft(&[None, Some(&input)], 2).unwrap().stack;
        assert_eq!((&made.kind, made.components.len()), (&book, 0));
    }
}
