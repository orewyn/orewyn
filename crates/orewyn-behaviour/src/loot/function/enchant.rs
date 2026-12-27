//! The three enchanting functions, with `EnchantmentHelper`'s selection.

use std::sync::Arc;

use serde_json::Value;

use super::apply::java_round;
use super::{Function, Op};
use crate::vanilla::loot::data::{LootData, key};
use crate::vanilla::loot::item::{Id, ItemStack};
use crate::vanilla::loot::number::Int;
use crate::vanilla::loot::random::{LootRandom, between, pick};
use crate::vanilla::loot::roll::Env;

impl Function {
    pub(crate) fn apply_enchantment(&self, stack: &mut ItemStack, env: &mut Env<'_, '_>) {
        match &self.op {
            Op::SetEnchantments(levels, add) => set_levels(stack, env, levels, *add),
            Op::EnchantRandomly(options, compatible) => {
                randomly(stack, env, options, *compatible);
            }
            Op::EnchantWithLevels(levels, options) => {
                let cost = levels.get(env.random);
                with_levels(stack, env, options, cost);
            }
            _ => {}
        }
    }
}

/// The component that holds a stack's enchantments.
fn component(stack: &ItemStack) -> &'static str {
    if stack.is("minecraft:enchanted_book") {
        "minecraft:stored_enchantments"
    } else {
        "minecraft:enchantments"
    }
}

fn update(stack: &mut ItemStack, change: impl FnOnce(&mut serde_json::Map<String, Value>)) {
    let component = component(stack);
    let old = stack.components.remove(component);
    let mut map = match old.map(Arc::unwrap_or_clone) {
        Some(Value::Object(map)) => map,
        _ => serde_json::Map::new(),
    };
    change(&mut map);
    if !map.is_empty() {
        stack.set(component, map.into());
    }
}

fn level_of(map: &serde_json::Map<String, Value>, id: &str) -> i32 {
    let level = map.get(id).and_then(Value::as_i64);
    level.and_then(|l| i32::try_from(l).ok()).unwrap_or(0)
}

/// Keeps the higher level.
fn enchant(stack: &mut ItemStack, id: &str, level: i32) {
    update(stack, |map| {
        let level = level_of(map, id).max(level.min(255));
        if level > 0 {
            map.insert(id.to_owned(), level.into());
        }
    });
}

fn set_levels(stack: &mut ItemStack, env: &mut Env<'_, '_>, levels: &[(Id, Int)], add: bool) {
    if stack.is("minecraft:book") {
        stack.item = Id::from("minecraft:enchanted_book");
    }
    update(stack, |map| {
        for (id, level) in levels {
            let old = if add { level_of(map, id) } else { 0 };
            let level = old.saturating_add(level.get(env.random)).clamp(0, 255);
            if level == 0 {
                map.remove(&**id);
            } else {
                map.insert(id.to_string(), level.into());
            }
        }
    });
}

fn randomly(
    stack: &mut ItemStack,
    env: &mut Env<'_, '_>,
    options: &[usize],
    only_compatible: bool,
) {
    let book = stack.is("minecraft:book");
    let check = only_compatible && !book;
    let item = (!stack.is_empty()).then(|| key(&stack.item));
    let enchantments = &env.data.enchantments;
    let fits = |at: &&usize| {
        let found = enchantments.get(**at);
        found.is_some_and(|(_, e)| !check || item.is_some_and(|i| e.supports(i)))
    };
    let count = options.iter().filter(fits).count();
    let chosen = pick(env.random, count).and_then(|n| options.iter().filter(fits).nth(n));
    let Some((id, chosen)) = chosen.and_then(|at| enchantments.get(*at)) else {
        return;
    };
    let level = between(env.random, 1, chosen.max_level);
    if book {
        *stack = ItemStack::new(Id::from("minecraft:enchanted_book"), 1);
    }
    enchant(stack, id, level);
}

/// What an enchanting table of `cost` levels would give.
fn with_levels(stack: &mut ItemStack, env: &mut Env<'_, '_>, options: &[usize], cost: i32) {
    let selected = select(env.data, env.random, stack, options, cost);
    if stack.is("minecraft:book") {
        *stack = ItemStack::new(Id::from("minecraft:enchanted_book"), 1);
    }
    let enchantments = &env.data.enchantments;
    for (at, level) in selected {
        if let Some((id, _)) = enchantments.get(at) {
            enchant(stack, id, level);
        }
    }
}

/// The chosen enchantments, as positions with their levels.
pub(crate) fn select(
    data: &LootData,
    random: &mut dyn LootRandom,
    stack: &ItemStack,
    options: &[usize],
    cost: i32,
) -> Vec<(usize, i32)> {
    let mut selected = Vec::new();
    let Some(enchantability) = data.items.enchantability(stack) else {
        return selected;
    };
    let spread = enchantability / 4 + 1;
    let drawn = random.int(spread) + random.int(spread);
    let cost = cost.saturating_add(1).saturating_add(drawn);
    let factor = (random.float() + random.float() - 1.0) * 0.15;
    #[expect(clippy::cast_precision_loss, reason = "costs are small")]
    let cost = cost as f32;
    let mut cost = java_round(cost + cost * factor).max(1);
    let book = stack.is("minecraft:book");
    let item = key(&stack.item);
    let enchantments = &data.enchantments;
    let mut available: Vec<(usize, i32, i32)> = Vec::with_capacity(options.len());
    available.extend(options.iter().filter_map(|at| {
        let (_, e) = enchantments.get(*at)?;
        let level = e.level_for(cost).filter(|_| book || e.is_primary(item))?;
        Some((*at, level, e.weight))
    }));
    if available.is_empty() {
        return selected;
    }
    take_weighted(&available, random, &mut selected);
    while random.int(50) <= cost {
        if let Some((last, _)) = selected.last() {
            available.retain(|(at, ..)| enchantments.compatible(*last, *at));
        }
        if available.is_empty() {
            break;
        }
        take_weighted(&available, random, &mut selected);
        cost /= 2;
    }
    selected
}

/// A weighted random item.
fn take_weighted(
    available: &[(usize, i32, i32)],
    random: &mut dyn LootRandom,
    selected: &mut Vec<(usize, i32)>,
) {
    let total = available
        .iter()
        .fold(0_i32, |sum, a| sum.saturating_add(a.2));
    if total <= 0 {
        return;
    }
    let mut left = random.int(total);
    for (at, level, weight) in available {
        left -= weight;
        if left < 0 {
            selected.push((*at, *level));
            return;
        }
    }
}
