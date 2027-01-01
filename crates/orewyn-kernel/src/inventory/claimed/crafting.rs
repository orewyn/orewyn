//! A crafting grid that no recipe takes, which plugins answer: in the player's own grid, at a
//! crafting table and in a crafter
//! ([ADR-3623](../../../../../docs/adr/ADR-3623-a-plugin-answers-a-crafting-grid-that-no-recipe-takes.md)).

use std::collections::BTreeSet;

use orewyn_contracts::logs::{self, Quote};

use super::super::click::{Crafting, Grid, Make, Slot};
use super::work::one_of_each;
use crate::kernel::claims::{Answer, CraftAnswer, Question};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{ItemStack, Made};

impl State {
    /// What plugins say the open crafting grid makes; `None` on a screen without one, or
    /// where a recipe takes the items.
    pub(super) fn claimed_crafting(
        &mut self,
        player: EntityId,
        grid: Option<&Grid>,
        slots: &[Slot],
    ) -> Option<Crafting> {
        let grid = grid?;
        let Make::Craft(width) = grid.make else {
            return None;
        };
        let inputs = slots.iter().skip(grid.first).take(grid.make.inputs());
        let inputs: Vec<Option<ItemStack>> = inputs.map(|s| s.stack.clone()).collect();
        let world = self.members.get(&player)?.clone();
        let made = self.plugin_craft(&world, &inputs, width)?;
        Some(Crafting { inputs, made })
    }

    /// What plugins make of the grid `inputs`, `width` wide. Only a grid that no recipe takes
    /// and that holds an item that a plugin names is asked about.
    pub(crate) fn plugin_craft(
        &mut self,
        world: &str,
        inputs: &[Option<ItemStack>],
        width: usize,
    ) -> Option<Made> {
        let names: Vec<&str> = inputs.iter().flatten().map(|s| &*s.kind.name).collect();
        let owners = self.claims.crafting(&names);
        let filled: Vec<Option<&ItemStack>> = inputs.iter().map(Option::as_ref).collect();
        if owners.is_empty() || self.inventories.data.recipes.make(&filled, width).is_some() {
            return None;
        }
        let (grid, width) = (one_of_each(inputs), u8::try_from(width).ok()?);
        owners.into_iter().find_map(|owner| {
            let question = Question::Craft {
                grid: grid.clone(),
                width,
            };
            match self.ask_crafting(world, owner, question) {
                Some(Answer::Crafted(Some(answer))) => self.read_crafted(owner, &answer, inputs),
                _ => None,
            }
        })
    }

    /// The answer as the grid takes it. One that does not hold makes nothing, so that no
    /// answer leaves an item in a cell that gave none, or two in one cell.
    fn read_crafted(
        &self,
        owner: u16,
        answer: &CraftAnswer,
        inputs: &[Option<ItemStack>],
    ) -> Option<Made> {
        let mut results = self.read_answer(owner, &answer.becomes);
        let left = self.read_answer(owner, &answer.remainders);
        let mut seen = BTreeSet::new();
        let holds = left.iter().all(|(cell, stack)| {
            let filled = inputs.get(usize::from(*cell)).is_some_and(Option::is_some);
            filled && stack.count > 0 && seen.insert(*cell)
        });
        let stack = results.pop().map(|r| r.1).filter(|s| s.count > 0);
        let Some(stack) = stack.filter(|_| holds && results.is_empty()) else {
            let plugin = self.claims.id(owner);
            let plugin = plugin.map_or_else(String::new, ToString::to_string);
            if let Some(why) = logs::quote(plugin, Quote::Refusal, "no crafting result") {
                tracing::warn!(exception.message = %why, "a crafting answer does not hold");
            }
            return None;
        };
        let left = left.into_iter().map(|(c, s)| (usize::from(c), s));
        Some(Made {
            stack,
            keep: Vec::new(),
            left: Some(left.collect()),
        })
    }
}
