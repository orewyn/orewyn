//! A click in the recipe book: the items of the recipe go from the inventory into the grid or
//! the furnace.

use std::sync::Arc;

use crate::model::item::{
    BookKind, BookRecipe, BookUpdate, CookingKind, ItemStack, Look, PlaceRecipe, Recipes,
};
use crate::model::{ClientAction, GameMode, PlayerCommand};

use super::click::Slot;
use super::click::moves::fill;
use super::container::Kind;
use super::layout::{self, Layout, Open, SlotRef};
use super::spots::{Cell, assign, spots};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The output slot of a furnace screen.
const FURNACE_OUTPUT: usize = 2;

/// The most that one slot holds.
const MOST: u8 = 99;

/// The book of a screen, the width of its grid and the first of its input slots.
fn station(open: Option<&Open>) -> Option<(BookKind, usize, usize)> {
    Some(match open.map(|o| o.kind) {
        None => (BookKind::Crafting, 2, 1),
        Some(Kind::Crafting) => (BookKind::Crafting, 3, 1),
        Some(Kind::Furnace(kind)) => match kind {
            CookingKind::Smelting => (BookKind::Furnace, 1, 0),
            CookingKind::Blasting => (BookKind::BlastFurnace, 1, 0),
            CookingKind::Smoking => (BookKind::Smoker, 1, 0),
            CookingKind::Campfire => return None,
        },
        _ => return None,
    })
}

/// The slot of the window that a recipe fills first: what plugins see as clicked.
fn input_slot(open: Option<&Open>) -> i16 {
    station(open).map_or(0, |s| i16::try_from(s.2).unwrap_or(0))
}

/// Whether the book may take a stack: never a used one, and one with changed components,
/// such as a name or an enchantment, only for the potion of a recipe that reads it.
fn usable(recipe: &BookRecipe, stack: &ItemStack) -> bool {
    // ponytail: components are not read, so any changed stack is left alone. Upgrade path:
    // vanilla's rule, no enchantment and no custom name, with typed components.
    stack.damage == 0 && (stack.components.is_empty() || matches!(recipe.look, Look::Potion { .. }))
}

/// Each sort of stack in the pool and how many of it there are.
fn sorts(recipe: &BookRecipe, slots: &[Slot], pool: &[usize]) -> Vec<(ItemStack, u32)> {
    let mut sorts: Vec<(ItemStack, u32)> = Vec::new();
    let stacks = pool.iter().filter_map(|&i| slots.get(i)?.stack.as_ref());
    for stack in stacks.filter(|s| usable(recipe, s)) {
        match sorts.iter_mut().find(|s| s.0.same_as(stack)) {
            Some(sort) => sort.1 += u32::from(stack.count),
            None => sorts.push((stack.clone(), stack.count.into())),
        }
    }
    sorts
}

/// Whether the inputs already hold this recipe, and then the smallest of their counts.
fn placed(cells: &[Cell<'_>], slots: &[Slot], inputs: &[usize]) -> Option<u8> {
    let mut least = None;
    for (at, &slot) in inputs.iter().enumerate() {
        let stack = slots.get(slot)?.stack.as_ref();
        let cell = cells.iter().find(|c| c.0 == at);
        match (cell, stack) {
            (Some(cell), Some(stack)) if cell.1.contains(&stack.kind.id) => {
                least = Some(least.map_or(stack.count, |l: u8| l.min(stack.count)));
            }
            (None, None) => {}
            _ => return None,
        }
    }
    least
}

/// Moves `amount` of a sort from the pool into the slot.
fn move_into(slots: &mut [Slot], pool: &[usize], sort: &ItemStack, amount: u8, to: usize) {
    let mut left = amount;
    for &from in pool {
        let Some(slot) = slots.get_mut(from) else {
            continue;
        };
        let Some(stack) = slot.stack.take_if(|s| s.same_as(sort)) else {
            continue;
        };
        let take = left.min(stack.count);
        slot.stack = stack.with_count(stack.count - take);
        left -= take;
        if left == 0 {
            break;
        }
    }
    if let Some(slot) = slots.get_mut(to) {
        slot.stack = sort.with_count(amount - left);
    }
}

/// The slots after the recipe is placed; `false` when the items for it are not there, and
/// then the inputs are empty. `None` when the inputs cannot be emptied.
fn fill_recipe(
    recipe: &BookRecipe,
    cells: &[Cell<'_>],
    mut slots: Vec<Slot>,
    (inputs, output): (&[usize], Option<usize>),
    pool: &[usize],
    max: bool,
    recipes: &Recipes,
) -> Option<(Vec<Slot>, bool)> {
    let again = placed(cells, &slots, inputs);
    // Vanilla takes a furnace's output back too.
    for &i in inputs.iter().chain(&output) {
        let mut stack = slots.get_mut(i)?.stack.take();
        fill(&mut slots, pool, &mut stack, recipes);
        if stack.is_some() {
            return None;
        }
    }
    let have = sorts(recipe, &slots, pool);
    let Some((most, _)) = (1..=MOST)
        .rev()
        .find_map(|n| Some((n, assign(cells, &have, n)?)))
    else {
        return Some((slots, false));
    };
    let amount = match again {
        _ if max => most,
        Some(count) => count.saturating_add(1).min(most),
        None => 1,
    };
    for (cell, sort) in cells.iter().zip(assign(cells, &have, amount)?) {
        let (to, sort) = (*inputs.get(cell.0)?, &have.get(sort)?.0);
        move_into(&mut slots, pool, sort, amount, to);
    }
    Some((slots, true))
}

impl State {
    /// Adds to a click on a screen what plugins see of it: the block of the open container
    /// and, for a click in the recipe book, the slot.
    pub(crate) fn locate_window(&mut self, player: EntityId, action: &mut ClientAction) {
        match action {
            ClientAction::ContainerClick(click) => {
                click.block = self.open_block(player, click.window);
            }
            ClientAction::PlaceRecipe(place) => {
                place.block = self.open_block(player, place.window);
                place.slot = input_slot(self.inventory(player).open.as_ref());
            }
            _ => {}
        }
    }

    pub(crate) fn place_recipe(&mut self, player: EntityId, place: PlaceRecipe) {
        let open = self.inventory(player).open.clone();
        if place.window != open.as_ref().map_or(0, |o| o.window)
            || self.game_mode(player) == GameMode::Spectator
        {
            return self.show_window(player);
        }
        if let Some(open) = &open
            && !self.still_valid(player, open)
        {
            return self.close_screen(player, true);
        }
        let data = Arc::clone(&self.inventories.data);
        let Some((book, width, first)) = station(open.as_ref()) else {
            return;
        };
        let Some(recipe) = data.recipes.book.get(place.recipe) else {
            return;
        };
        let known = self.inventory(player).book.known.contains(&*recipe.name);
        let Some(cells) = spots(recipe, width).filter(|_| known && recipe.kind == book) else {
            return;
        };
        let layout = layout::of(open.as_ref());
        let before = self.assemble(player, open.as_ref(), &layout);
        let inputs: Vec<usize> = (first..first + width * width).collect();
        let pool = main_slots(&layout);
        let done = fill_recipe(
            recipe,
            &cells,
            before.clone(),
            (&inputs, (width == 1).then_some(FURNACE_OUTPUT)),
            &pool,
            place.max,
            &data.recipes,
        );
        let Some((after, filled)) = done else {
            return self.show_window(player);
        };
        let nothing = (Vec::new(), Vec::new());
        self.apply_slots(player, open.as_ref(), &layout, &before, &after, nothing);
        if !filled {
            let ghost = BookUpdate::Ghost {
                window: place.window,
                recipe: Arc::clone(recipe),
            };
            self.send_command(player, PlayerCommand::RecipeBook(Box::new(ghost)));
        }
    }
}

/// The places of the screen that are the player's hotbar and main inventory, in the order
/// that vanilla looks through them.
fn main_slots(layout: &Layout) -> Vec<usize> {
    let among = |from: std::ops::Range<usize>| {
        let own = move |&i: &usize| {
            let at = layout.slots.get(i).map(|s| s.0);
            matches!(at, Some(SlotRef::Own(n)) if from.contains(&n))
        };
        (0..layout.slots.len()).filter(own)
    };
    among(36..45).chain(among(9..36)).collect()
}
