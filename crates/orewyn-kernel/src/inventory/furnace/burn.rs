//! What one tick does to a furnace: burning fuel and cooking.

use crate::model::item::{Cooking, CookingKind, ItemStack};

use super::{Active, FUEL, INPUT, OUTPUT};
use crate::kernel::inventory::claimed::RETRY_TICKS;
use crate::kernel::inventory::click::split;
use crate::kernel::tick::State;
use orewyn_contracts::BlockHook;
use orewyn_shared::world::behaviour::Pos;

impl State {
    /// One tick of one furnace. Returns whether its items changed.
    pub(super) fn burn(&self, f: &mut Active, recipe: Option<&Cooking>) -> bool {
        f.times.lit = f.times.lit.saturating_sub(1);
        let made = recipe
            .map(|r| r.result.clone())
            .filter(|made| match &f.slots[OUTPUT] {
                Some(out) => {
                    out.same_as(made) && out.count.saturating_add(made.count) <= out.kind.max_stack
                }
                None => true,
            });
        let Some(made) = made else {
            f.times.cooked = if f.times.lit > 0 {
                0
            } else {
                f.times.cooked.saturating_sub(2)
            };
            return false;
        };
        // The input got a recipe while it lay here: a plugin added one.
        if f.times.cook_total == 0 {
            f.times.cook_total = recipe.map_or(0, |r| r.time);
        }
        let mut changed = false;
        if f.times.lit == 0 {
            changed = self.refuel(f);
        }
        if f.times.lit == 0 {
            f.times.cooked = f.times.cooked.saturating_sub(2);
            return changed;
        }
        f.times.cooked = f.times.cooked.saturating_add(1);
        if f.times.cooked >= f.times.cook_total {
            f.times.cooked = 0;
            let count = f.slots[OUTPUT].as_ref().map_or(0, |o| o.count);
            f.slots[OUTPUT] = made.with_count(count.saturating_add(made.count));
            // Counted until a player takes the output.
            if let Some(recipe) = recipe {
                let times = f.used.entry(recipe.recipe.to_string()).or_default();
                *times = times.saturating_add(1);
            }
            let _ = split(&mut f.slots[INPUT], 1);
            return true;
        }
        changed
    }

    fn refuel(&self, f: &mut Active) -> bool {
        let Some(fuel) = f.slots[FUEL].as_ref() else {
            return false;
        };
        // A blast furnace and a smoker cook twice as fast and burn fuel twice as fast.
        let per = if f.kind == CookingKind::Smelting {
            1
        } else {
            2
        };
        let time = u16::try_from(fuel.kind.fuel / per).unwrap_or(u16::MAX);
        if time == 0 {
            return false;
        }
        let left = fuel
            .kind
            .remainder
            .as_deref()
            .and_then(|r| self.inventories.data.table.get(r))
            .and_then(|k| ItemStack::new(k, 1));
        f.times.lit = time;
        f.times.lit_total = time;
        let _ = split(&mut f.slots[FUEL], 1);
        if f.slots[FUEL].is_none() {
            f.slots[FUEL] = left;
        }
        true
    }

    /// What the input of a furnace cooks into: the answer of the plugin that claims the
    /// block, or else the recipe.
    pub(super) fn cooking(
        &mut self,
        world: &str,
        pos: Pos,
        furnace: &mut Active,
    ) -> Option<Cooking> {
        let input = furnace.slots[INPUT].clone()?;
        let Some(owner) = self.station(world, pos, BlockHook::Smelt) else {
            let recipes = &self.inventories.data.recipes;
            return recipes.cooking.get(&(furnace.kind, input.kind.id)).cloned();
        };
        if !furnace.asked.as_ref().is_some_and(|a| a.0.same_as(&input)) {
            if furnace.retry > self.tick {
                return None;
            }
            let Ok(answer) = self.claimed_cooking(world, pos, owner, furnace.kind, &input) else {
                furnace.retry = self.tick + RETRY_TICKS;
                return None;
            };
            // Another input, also of the same kind, starts to cook from the beginning.
            if furnace.asked.is_some() {
                furnace.times.cooked = 0;
            }
            if let Some(cooking) = &answer {
                furnace.times.cook_total = cooking.time;
            }
            furnace.asked = Some((input, answer));
        }
        furnace.asked.as_ref()?.1.clone()
    }
}
