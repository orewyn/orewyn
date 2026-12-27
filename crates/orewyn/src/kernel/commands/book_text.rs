//! A written book gets its selectors and scores filled in when it is first opened or put
//! on a lectern, as vanilla does
//! ([commands guide](../../../../../docs/guides/commands.md#written-books)).

use crate::model::item::ItemStack;

use super::Source;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::command::ArgKind;
use crate::model::{Hand, Shown};

/// The level at which vanilla resolves the book of a lectern, whoever puts it there.
const LECTERN_LEVEL: u8 = 2;

impl State {
    /// Fills in the book that `player` reads out of a hand.
    pub(crate) fn resolve_held_book(
        &mut self,
        player: EntityId,
        (hand, hotbar): (Hand, u8),
        book: &ItemStack,
    ) {
        let by = self.source(Some(player));
        if let Some(resolved) = self.resolved_book(&by, book) {
            let inventory = self.inventory(player);
            inventory.set_held(hand, hotbar, Some(resolved));
            self.show_window(player);
        }
    }

    /// The book that `player` puts on the lectern at `pos`, filled in: the player is `@s`,
    /// and the place is the lectern.
    pub(crate) fn lectern_book(
        &self,
        player: EntityId,
        (world, pos): (&str, [i32; 3]),
        book: ItemStack,
    ) -> ItemStack {
        let by = Source {
            level: LECTERN_LEVEL,
            world: world.to_owned(),
            position: pos.map(|c| f64::from(c) + 0.5),
            rotation: [0.0, 0.0],
            ..self.source(Some(player))
        };
        self.resolved_book(&by, &book).unwrap_or(book)
    }

    /// The written book with its pages filled in for `by`; `None` if there is nothing to
    /// change.
    fn resolved_book(&self, by: &Source, book: &ItemStack) -> Option<ItemStack> {
        let format = self.inventories.data.format.clone()?;
        let mut find = |word: &str| {
            let found = self.find(by, &ArgKind::Entities, word)?;
            Ok(found.into_iter().map(|id| self.shown(id)).collect())
        };
        let components = format.resolve_book(&book.components, &mut find)?;
        let mut resolved = book.clone();
        resolved.components = components.into();
        Some(resolved)
    }

    /// An entity as a selector in a book shows it.
    fn shown(&self, id: EntityId) -> Shown {
        if let Some((&uuid, _)) = self.players.iter().find(|(_, e)| **e == id) {
            return Shown {
                name: Some(self.player_name(id)),
                entity: Some(("player", uuid)),
            };
        }
        let entity = self.entities.all.get(&id);
        let named = entity.is_none_or(|e| e.custom_name().is_some());
        let entity = entity.and_then(|e| Some((e.kind.info()?.name, e.uuid)));
        Shown {
            name: (named || entity.is_none()).then(|| self.entity_name(id)),
            entity,
        }
    }
}
