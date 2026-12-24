//! The client side of the recipe book.

use crate::protocol::VarInt;
use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::serverbound::{
    PlaceRecipe, RecipeBookChangeSettings, RecipeBookSeenRecipe,
};
use crate::protocol::generated::types::{
    RecipeBookType, RecipeBookTypeSettings, RecipeDisplay, SlotDisplay,
};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;
use crate::tools::testclient::world::Seen;

/// A recipe of the book, as far as tests read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    /// The ID that the client clicks it by.
    pub id: i32,
    /// The item and the count made, if the display shows a plain stack.
    pub result: Option<(i32, i32)>,
    /// Bit 1 shows a toast, bit 2 highlights it.
    pub flags: i8,
}

/// What one packet said about the recipe book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BookSeen {
    /// `(open, filtering)` of the crafting, furnace, blast furnace and smoker books.
    Settings([(bool, bool); 4]),
    /// Recipes joined, or are the whole book with `replace`.
    Added {
        /// Whether they replace the book.
        replace: bool,
        /// The recipes.
        recipes: Vec<Recipe>,
    },
    /// These recipes left.
    Removed(Vec<i32>),
    /// A ghost recipe in a window, with what it makes.
    Ghost(i32, Option<(i32, i32)>),
}

fn result(display: &RecipeDisplay) -> Option<(i32, i32)> {
    let (RecipeDisplay::CraftingShapeless { result: slot, .. }
    | RecipeDisplay::CraftingShaped { result: slot, .. }
    | RecipeDisplay::Furnace { result: slot, .. }) = display
    else {
        return None;
    };
    match slot {
        SlotDisplay::ItemStack { stack } => Some((stack.item.0, stack.count.0)),
        _ => None,
    }
}

/// What a recipe book packet shows.
pub(crate) fn seen(packet: &Clientbound) -> Option<Seen> {
    let flags = |s: &RecipeBookTypeSettings| (s.open, s.filtering);
    Some(Seen::Book(match packet {
        Clientbound::RecipeBookSettings(s) => {
            BookSeen::Settings([&s.crafting, &s.furnace, &s.blast_furnace, &s.smoker].map(flags))
        }
        Clientbound::RecipeBookAdd(a) => BookSeen::Added {
            replace: a.replace,
            recipes: a
                .entries
                .iter()
                .map(|e| Recipe {
                    id: e.contents.id.0,
                    result: result(&e.contents.display),
                    flags: e.flags,
                })
                .collect(),
        },
        Clientbound::RecipeBookRemove(r) => {
            BookSeen::Removed(r.recipes.iter().map(|i| i.0).collect())
        }
        Clientbound::PlaceGhostRecipe(g) => BookSeen::Ghost(g.container_id.0, result(&g.recipe)),
        _ => return None,
    }))
}

impl TestClient {
    /// Clicks a recipe of the book, with shift for as many as possible.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn place_recipe(
        &mut self,
        window: i32,
        recipe: i32,
        max: bool,
    ) -> Result<(), ClientError> {
        self.send_packet(&PlaceRecipe {
            container: VarInt(window),
            recipe: VarInt(recipe),
            use_max_items: max,
        })
        .await
    }

    /// Opens, closes or filters a recipe book.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn book_settings(
        &mut self,
        book: RecipeBookType,
        open: bool,
        filtering: bool,
    ) -> Result<(), ClientError> {
        self.send_packet(&RecipeBookChangeSettings {
            book,
            open,
            filtering,
        })
        .await
    }

    /// Looks at a recipe, which loses its highlight.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn see_recipe(&mut self, recipe: i32) -> Result<(), ClientError> {
        self.send_packet(&RecipeBookSeenRecipe {
            recipe: VarInt(recipe),
        })
        .await
    }
}
