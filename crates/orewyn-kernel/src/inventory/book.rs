//! What a player's recipe book holds, and what the client is told of it
//! ([ADR-0287](../../../../docs/adr/ADR-0287-the-recipe-book.md)).

use std::sync::Arc;

use std::collections::BTreeSet;

use orewyn_shared::world::game_rules::LIMITED_CRAFTING;

use crate::model::item::{BookKind, BookSettings, BookUpdate, ItemData, RecipeBook};
use crate::model::{ClientAction, Deed, PlayerCommand};
use orewyn_contracts::Part;

use super::container::Kind;
use crate::kernel::statistics::facts::Fact;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    fn tell_book(&mut self, player: EntityId, update: BookUpdate) {
        self.send_command(player, PlayerCommand::RecipeBook(Box::new(update)));
    }

    /// What is saved of a player's recipe book.
    pub(crate) fn saved_book(&self, player: EntityId) -> RecipeBook {
        let inventory = self.inventories.players.get(&player);
        inventory.map(|i| i.book.clone()).unwrap_or_default()
    }

    /// Lets plugins read which recipes `player` has unlocked, as they are now.
    fn publish_recipes(&mut self, player: EntityId) {
        let known = Arc::new(self.inventory(player).book.known.clone());
        self.worlds
            .set_client(player, |row| row.recipes = Arc::clone(&known));
    }

    /// Takes the recipes that plugins edited since the last tick, and shows them to players.
    pub(crate) fn apply_recipe_edits(&mut self) {
        let edits = self.inventories.data.edits.as_ref();
        let Some(recipes) = edits.and_then(|e| e.take()) else {
            return;
        };
        let mut data = ItemData::clone(&self.inventories.data);
        data.recipes = recipes;
        self.inventories.data = Arc::new(data);
        self.share_item_data();
        let players: Vec<EntityId> = self.inventories.players.keys().copied().collect();
        for player in players {
            if !self.clients.contains_key(&player) {
                continue;
            }
            // These screens were opened with the recipes that there were.
            let open = self.inventory(player).open.as_ref();
            if open.is_some_and(|o| matches!(o.kind, Kind::Stonecutter | Kind::Smithing)) {
                self.close_screen(player, true);
            } else {
                self.show_window(player);
            }
            self.join_book(player, None);
        }
    }

    /// Gives a player who joins what its book held, and tells the client all of it.
    pub(super) fn join_book(&mut self, player: EntityId, saved: Option<&RecipeBook>) {
        if let Some(saved) = saved {
            self.inventory(player).book = saved.clone();
        }
        self.publish_recipes(player);
        let data = Arc::clone(&self.inventories.data);
        let book = &self.inventory(player).book;
        let entries = book
            .known
            .iter()
            .filter_map(|name| {
                let id = data.recipes.book.id(name)?;
                let recipe = Arc::clone(data.recipes.book.get(id)?);
                Some((id, recipe, false, book.highlight.contains(name)))
            })
            .collect();
        let settings = book.settings;
        self.tell_book(player, BookUpdate::Settings(settings));
        self.tell_book(
            player,
            BookUpdate::Add {
                entries,
                replace: true,
            },
        );
    }

    /// What the grid of `player` may make, where the `limited_crafting` of its world is on.
    pub(super) fn unlocked_only(&mut self, player: EntityId) -> Option<BTreeSet<String>> {
        let world = self.members.get(&player)?.clone();
        if !self.rules_of(&world).bool(LIMITED_CRAFTING) {
            return None;
        }
        // ponytail: a copy for each click and view. Upgrade path: the book behind an `Arc`.
        Some(self.inventory(player).book.known.clone())
    }

    /// Unlocks the recipes of these names, and returns how many were new. A name that the
    /// book cannot show does nothing.
    pub(crate) fn award_recipes<'a>(
        &mut self,
        player: EntityId,
        names: impl IntoIterator<Item = &'a str>,
    ) -> usize {
        let data = Arc::clone(&self.inventories.data);
        let book = &mut self.inventory(player).book;
        let entries: Vec<_> = names
            .into_iter()
            .filter_map(|name| {
                let id = data.recipes.book.id(name)?;
                let recipe = Arc::clone(data.recipes.book.get(id)?);
                if !book.known.insert(name.to_owned()) {
                    return None;
                }
                book.highlight.insert(name.to_owned());
                let toast = recipe.notification;
                Some((id, recipe, toast, true))
            })
            .collect();
        let new = entries.len();
        if new > 0 {
            self.publish_recipes(player);
        }
        let unlocked: Vec<String> = entries.iter().map(|e| e.1.name.to_string()).collect();
        if new > 0 {
            self.tell_book(
                player,
                BookUpdate::Add {
                    entries,
                    replace: false,
                },
            );
        }
        for name in unlocked {
            self.deed(player, || Deed::Unlocked(name));
        }
        new
    }

    /// Locks the recipes of these names again, and returns how many were unlocked.
    pub(crate) fn revoke_recipes<'a>(
        &mut self,
        player: EntityId,
        names: impl IntoIterator<Item = &'a str>,
    ) -> usize {
        let data = Arc::clone(&self.inventories.data);
        let book = &mut self.inventory(player).book;
        let ids: Vec<u32> = names
            .into_iter()
            .filter(|name| book.known.remove(*name))
            .inspect(|name| {
                book.highlight.remove(*name);
            })
            .filter_map(|name| data.recipes.book.id(name))
            .collect();
        let gone = ids.len();
        if gone > 0 {
            self.publish_recipes(player);
            self.tell_book(player, BookUpdate::Remove(ids));
        }
        gone
    }

    /// Unlocks or locks what a plugin names, as `recipe give` and `recipe take` do.
    pub(crate) fn change_recipes(&mut self, player: EntityId, wanted: &str, give: bool) {
        let data = Arc::clone(&self.inventories.data);
        // The host refused an unknown name; an edit of this tick may have removed it since.
        let Some(names) = data.recipes.book.named(wanted) else {
            return;
        };
        if give {
            self.award_recipes(player, names);
        } else {
            self.revoke_recipes(player, names);
        }
    }

    /// Unlocks the recipe that made `result` of the items of a crafting grid.
    pub(super) fn award_crafted(&mut self, player: EntityId, result: i32, grid: &[i32]) {
        let data = Arc::clone(&self.inventories.data);
        // ponytail: several dyes on one item unlock nothing, as the book's entry takes one.
        // Upgrade path: matching that names its recipe.
        let made = data
            .recipes
            .book
            .recipes()
            .iter()
            .find(|r| r.kind == BookKind::Crafting && r.result.0 == result && r.takes(grid));
        if let Some(recipe) = made {
            self.tell_fact(player, Fact::UsedRecipe(&recipe.name));
            if self.cfg.parts.on(Part::RecipeBook) {
                self.award_recipes(player, [&*recipe.name]);
            }
            self.deed(player, || Deed::Crafted(recipe.name.to_string()));
        }
    }

    /// Takes what only changes the book's state. Returns whether the action was such.
    pub(super) fn book_action(&mut self, player: EntityId, action: &ClientAction) -> bool {
        match *action {
            ClientAction::BookSettings {
                book,
                open,
                filtering,
            } => self.book_settings(player, book, BookSettings { open, filtering }),
            ClientAction::RecipeSeen(id) => self.recipe_seen(player, id),
            _ => return false,
        }
        true
    }

    fn book_settings(&mut self, player: EntityId, kind: BookKind, set: BookSettings) {
        let settings = &mut self.inventory(player).book.settings;
        let at = BookKind::ALL.iter().position(|k| *k == kind);
        if let Some(entry) = at.and_then(|at| settings.get_mut(at)) {
            *entry = set;
        }
    }

    /// The player looked at a recipe, which loses its highlight.
    fn recipe_seen(&mut self, player: EntityId, id: u32) {
        let data = Arc::clone(&self.inventories.data);
        if let Some(recipe) = data.recipes.book.get(id) {
            self.inventory(player).book.highlight.remove(&*recipe.name);
        }
    }
}
