//! Applying functions to a stack. The order of random draws is vanilla's.

use std::sync::Arc;

use serde_json::{Value, json};

use super::{Formula, Function, Op};
use crate::vanilla::loot::condition::level_on;
use crate::vanilla::loot::item::{Id, ItemStack};
use crate::vanilla::loot::random::pick;
use crate::vanilla::loot::roll::{Env, MAX_STACK_COUNT};

/// Effects that act at once, so a stew keeps their duration unscaled.
// ponytail: a list, as the data has no mob effect registry. Upgrade path: the
// effect registry of 0.3.1 says which effects are instantaneous.
const INSTANT: [&str; 3] = [
    "minecraft:instant_health",
    "minecraft:instant_damage",
    "minecraft:saturation",
];

impl Function {
    pub(crate) fn apply(&self, stack: &mut ItemStack, env: &mut Env<'_, '_>) {
        if self.condition.as_ref().is_some_and(|c| !c.test(env)) {
            return;
        }
        match &self.op {
            Op::Sequence(functions) => functions.iter().for_each(|f| f.apply(stack, env)),
            Op::SetCount(count, add) => {
                let base = if *add { stack.count } else { 0 };
                let drawn = count.get(env.random);
                stack.set_count(base.saturating_add(drawn));
            }
            Op::ExplosionDecay => decay(stack, env),
            Op::ApplyBonus(enchantment, formula) => {
                if let Some(tool) = env.context.tool {
                    let level = level_on(tool, enchantment);
                    stack.set_count(bonus(*formula, stack.count, level, env));
                }
            }
            Op::EnchantedCountIncrease {
                enchantment,
                count,
                limit,
            } => {
                let level = env.attacker_level(enchantment);
                if level != 0 {
                    #[expect(clippy::cast_precision_loss, reason = "levels are at most 255")]
                    let extra = java_round(level as f32 * count.get(env.random));
                    stack.set_count(stack.count.saturating_add(extra));
                    if *limit > 0 {
                        stack.set_count(stack.count.min(*limit));
                    }
                }
            }
            Op::LimitCount(min, max) => {
                let min = min.as_ref().map(|m| m.get(env.random));
                let max = max.as_ref().map(|m| m.get(env.random));
                let low = min.map_or(stack.count, |m| stack.count.max(m));
                stack.set_count(max.map_or(low, |m| low.min(m)));
            }
            Op::Discard => stack.set_count(0),
            Op::Filtered {
                filter,
                on_pass,
                on_fail,
            } => {
                let branch = if filter.test(stack) { on_pass } else { on_fail };
                if let Some(function) = branch {
                    function.apply(stack, env);
                }
            }
            _ => self.apply_component(stack, env),
        }
    }

    fn apply_component(&self, stack: &mut ItemStack, env: &mut Env<'_, '_>) {
        let context = env.context;
        match &self.op {
            Op::SetDamage(damage, add) => set_damage(stack, env, damage, *add),
            Op::SetPotion(potion) => {
                stack.set("minecraft:potion_contents", json!({ "potion": &**potion }));
            }
            Op::SetStewEffect(effects) => {
                if stack.is("minecraft:suspicious_stew") {
                    add_stew_effect(stack, env, effects);
                }
            }
            Op::SetOminousBottleAmplifier(amplifier) => {
                let amplifier = amplifier.get(env.random).clamp(0, 4);
                stack.set("minecraft:ominous_bottle_amplifier", amplifier.into());
            }
            Op::SetInstrument(options) => {
                if let Some(chosen) = pick(env.random, options.len()).and_then(|i| options.get(i)) {
                    stack.set("minecraft:instrument", Value::from(&**chosen));
                }
            }
            Op::SetComponents(components) => {
                for (key, value) in components {
                    let value = Arc::clone(value);
                    stack.components.insert(Id::clone(key), value);
                }
            }
            Op::CopyState(properties) => copy_state(stack, env, properties),
            Op::CopyComponents(include, exclude) => {
                for (key, value) in context.block_entity.into_iter().flatten() {
                    let wanted = include.as_ref().is_none_or(|i| i.contains(key));
                    if wanted && !exclude.contains(key) {
                        let value = Arc::clone(value);
                        stack.components.insert(Id::clone(key), value);
                    }
                }
            }
            Op::FurnaceSmelt(use_input_count) => smelt(stack, env, *use_input_count),
            Op::ExplorationMap {
                destination,
                decoration,
                zoom,
                skip_existing,
            } => {
                let map = context.world.filter(|_| !stack.is_empty()).and_then(|w| {
                    w.exploration_map(destination, decoration, *zoom, *skip_existing)
                });
                stack.components.extend(map.into_iter().flatten());
            }
            _ => self.apply_enchantment(stack, env),
        }
    }
}

fn decay(stack: &mut ItemStack, env: &mut Env<'_, '_>) {
    if let Some(radius) = env.context.explosion_radius {
        let chance = 1.0 / radius;
        let survivors = (0..stack.count.min(MAX_STACK_COUNT))
            .filter(|_| env.random.float() <= chance)
            .count();
        stack.set_count(i32::try_from(survivors).unwrap_or(i32::MAX));
    }
}

fn bonus(formula: Formula, count: i32, level: i32, env: &mut Env<'_, '_>) -> i32 {
    match formula {
        Formula::OreDrops if level > 0 => {
            let extra = (env.random.int(level.saturating_add(2)) - 1).max(0);
            count.saturating_mul(extra + 1)
        }
        Formula::OreDrops => count,
        Formula::UniformBonus(multiplier) => {
            let bound = multiplier.saturating_mul(level).saturating_add(1);
            count.saturating_add(env.random.int(bound))
        }
        Formula::Binomial { extra, probability } => {
            (0..level.saturating_add(extra).min(MAX_STACK_COUNT)).fold(count, |n, _| {
                n.saturating_add(i32::from(env.random.float() < probability))
            })
        }
    }
}

/// Java's `Math.round(float)`: the nearest integer, halves upwards.
pub(crate) fn java_round(value: f32) -> i32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java saturates the same way"
    )]
    let rounded = (f64::from(value) + 0.5).floor() as i32;
    rounded
}

fn set_damage(
    stack: &mut ItemStack,
    env: &mut Env<'_, '_>,
    damage: &crate::vanilla::loot::number::Float,
    add: bool,
) {
    let Some(max) = env.data.items.max_damage(stack) else {
        return;
    };
    #[expect(clippy::cast_precision_loss, reason = "durability is small")]
    let max = max as f32;
    let current = stack.components.get("minecraft:damage");
    let current = current.and_then(|d| d.as_i64()).unwrap_or(0);
    #[expect(clippy::cast_precision_loss, reason = "durability is small")]
    let left = if add { 1.0 - current as f32 / max } else { 0.0 };
    let fraction = (damage.get(env.random) + left).clamp(0.0, 1.0);
    #[expect(clippy::cast_possible_truncation, reason = "Mth.floor of 0..=max")]
    let value = ((1.0 - fraction) * max).floor() as i32;
    stack.set("minecraft:damage", value.into());
}

fn add_stew_effect(
    stack: &mut ItemStack,
    env: &mut Env<'_, '_>,
    effects: &[(Id, crate::vanilla::loot::number::Int)],
) {
    let Some((effect, duration)) = pick(env.random, effects.len()).and_then(|i| effects.get(i))
    else {
        return;
    };
    let mut duration = duration.get(env.random);
    if !INSTANT.contains(&&**effect) {
        duration = duration.saturating_mul(20);
    }
    let old = stack.components.get("minecraft:suspicious_stew_effects");
    let mut list = old.and_then(|l| l.as_array().cloned()).unwrap_or_default();
    list.push(json!({ "id": &**effect, "duration": duration }));
    stack.set("minecraft:suspicious_stew_effects", list.into());
}

fn copy_state(stack: &mut ItemStack, env: &mut Env<'_, '_>, properties: &[String]) {
    let Some(state) = env.context.block_state else {
        return;
    };
    let old = stack.components.get("minecraft:block_state");
    let mut map = old.and_then(|m| m.as_object().cloned()).unwrap_or_default();
    for name in properties {
        if let Some(value) = state.property(name) {
            map.insert(name.clone(), value.into());
        }
    }
    if !map.is_empty() {
        stack.set("minecraft:block_state", map.into());
    }
}

fn smelt(stack: &mut ItemStack, env: &mut Env<'_, '_>, use_input_count: bool) {
    if stack.is_empty() {
        return;
    }
    if let Some((item, count)) = env.data.smelting.result(&stack.item) {
        let inputs = if use_input_count { stack.count } else { 1 };
        let mut result = ItemStack::new(Id::clone(item), inputs.saturating_mul(*count));
        result.count = result.count.min(env.data.items.max_stack(&result));
        *stack = result;
    }
}
