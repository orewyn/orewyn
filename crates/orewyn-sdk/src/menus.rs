//! Menus: a chest screen with named items that a player cannot take
//! (`host:menus/write`). Each call applies after this tick's calls.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn shop(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     let bread = MenuItem::new("bread").name(text!("Bread").color("gold"));
//!     let menu = Menu::new(3, text!("Shop")).item(13, bread.count(8));
//!     ctx.open_menu(player, 1, &menu)
//! }
//! # let _ = shop;
//! ```

use alloc::vec::Vec;

use crate::text::Text;

/// What one slot of a menu shows: any [`Item`](crate::items::Item).
pub type MenuItem = crate::items::Item;

/// A menu of 1 to 6 rows of 9 slots.
#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    rows: u8,
    title: Text,
    items: Vec<(u8, MenuItem)>,
}

impl Menu {
    /// An empty menu.
    #[must_use]
    pub const fn new(rows: u8, title: Text) -> Self {
        Self {
            rows,
            title,
            items: Vec::new(),
        }
    }

    /// Puts an item in a slot, 0 at the top left, in place of what was there.
    #[must_use]
    pub fn item(mut self, slot: u8, item: MenuItem) -> Self {
        self.items.retain(|(s, _)| *s != slot);
        self.items.push((slot, item));
        self
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use super::Menu;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::items::pack;
    use crate::world::host::menus::write;

    impl Ctx {
        /// Opens a menu, or changes the one with this number that the player
        /// has open; each plugin numbers its own menus. A player sees one menu
        /// at a time: the last call wins.
        ///
        /// # Errors
        ///
        /// When the handle is stale, the menu does not have 1 to 6 rows, a
        /// slot is outside it, a count is not 1 to 99 or an item does not exist.
        pub fn open_menu(
            &mut self,
            player: PlayerHandle,
            number: u32,
            menu: &Menu,
        ) -> Result<(), Error> {
            let mut items = Vec::new();
            for (slot, item) in &menu.items {
                pack(&mut items, *slot, Some(item))?;
            }
            let title = menu.title.to_wire();
            Ok(write::open(
                player.to_wit(),
                number,
                menu.rows,
                &title,
                &items,
            )?)
        }

        /// Closes the menu with this number, if the player has it open.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn close_menu(&mut self, player: PlayerHandle, number: u32) -> Result<(), Error> {
            Ok(write::close(player.to_wit(), number)?)
        }
    }
}
