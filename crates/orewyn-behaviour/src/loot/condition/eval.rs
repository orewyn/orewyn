//! Testing conditions. The order of random draws is vanilla's.

use super::{Condition, Target};
use crate::vanilla::loot::context::Entity;
use crate::vanilla::loot::item::ItemStack;
use crate::vanilla::loot::roll::Env;

impl Condition {
    pub(crate) fn test(&self, env: &mut Env<'_, '_>) -> bool {
        let context = env.context;
        match self {
            Self::MatchBlock(predicate) => context.block_state.is_some_and(|b| predicate.test(b)),
            Self::SurvivesExplosion => context
                .explosion_radius
                .is_none_or(|radius| env.random.float() <= 1.0 / radius),
            Self::KilledByPlayer => context.killed_by_player,
            Self::Inverted(term) => !term.test(env),
            Self::AnyOf(terms) => terms.iter().any(|t| t.test(env)),
            Self::AllOf(terms) => terms.iter().all(|t| t.test(env)),
            Self::RandomChance(chance) => {
                let chance = chance.get(env.random);
                env.random.float() < chance
            }
            Self::RandomChanceEnchanted {
                unenchanted,
                enchanted,
                enchantment,
            } => {
                let level = env.attacker_level(enchantment);
                let chance = if level > 0 {
                    enchanted.get(level)
                } else {
                    *unenchanted
                };
                env.random.float() < chance
            }
            Self::TableBonus(enchantment, chances) => {
                let level = context.tool.map_or(0, |t| level_on(t, enchantment));
                let last = chances.len().saturating_sub(1);
                let level = usize::try_from(level).unwrap_or(0).min(last);
                chances
                    .get(level)
                    .is_some_and(|chance| env.random.float() < *chance)
            }
            Self::MatchTool(predicate) => context
                .tool
                .is_some_and(|tool| predicate.as_ref().is_none_or(|p| p.test(tool))),
            Self::DamageSource(predicate) => {
                context.damage_type.is_some() && predicate.as_ref().is_none_or(|p| p.test(context))
            }
            Self::EntityProperties(target, predicate) => {
                let entity: Option<&Entity<'_>> = match target {
                    Target::This | Target::Computed => context.this_entity,
                    Target::Attacker => context.attacker,
                    Target::DirectAttacker => context.direct_attacker,
                };
                predicate
                    .as_ref()
                    .is_none_or(|p| entity.is_some_and(|e| p.test(e)))
            }
            Self::LocationCheck(predicate, offset) => context
                .world
                .is_some_and(|world| predicate.as_ref().is_none_or(|p| p.test(world, *offset))),
        }
    }
}

/// The level of `enchantment` on a stack that is not an enchanted book.
pub(crate) fn level_on(stack: &ItemStack, enchantment: &str) -> i32 {
    let levels = stack.components.get("minecraft:enchantments");
    let level = levels
        .and_then(|l| l.get(enchantment))
        .and_then(serde_json::Value::as_i64);
    match level {
        Some(level) if !stack.is_empty() => i32::try_from(level).unwrap_or(0),
        _ => 0,
    }
}
