//! Menus: a chest screen with named items that a player cannot take
//! (`host:menus/write`). Each call applies after this tick's calls.
//!
//! ```
//! use loam::prelude::*;
//!
//! fn shop(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     let bread = MenuItem::new("bread").name(text!("Bread").color("gold"));
//!     let menu = Menu::new(3, text!("Shop")).item(13, bread.count(8));
//!     ctx.open_menu(player, 1, &menu)
//! }
//! # let _ = shop;
//! ```

use alloc::string::String;
use alloc::vec::Vec;

use crate::text::Text;

/// What one slot of a menu shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    item: String,
    count: u8,
    name: Option<Text>,
    lore: Vec<Text>,
}

impl MenuItem {
    /// One of the vanilla item `item`, such as `stone` (`minecraft:` may come first).
    #[must_use]
    pub fn new(item: &str) -> Self {
        Self {
            item: item.into(),
            count: 1,
            name: None,
            lore: Vec::new(),
        }
    }

    /// How many the slot shows, 1 to 99.
    #[must_use]
    pub const fn count(mut self, count: u8) -> Self {
        self.count = count;
        self
    }

    /// The name, instead of the vanilla one.
    #[must_use]
    pub fn name(mut self, name: Text) -> Self {
        self.name = Some(name);
        self
    }

    /// Adds a line below the name; at most 32.
    #[must_use]
    pub fn lore(mut self, line: Text) -> Self {
        self.lore.push(line);
        self
    }
}

/// A menu of 1 to 6 rows of 9 slots.
#[derive(Debug, Clone, PartialEq, Eq)]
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

#[cfg(loam_worlds)]
mod calls {
    use alloc::vec::Vec;

    use super::{Menu, MenuItem};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::text::Text;
    use crate::world::host::menus::write;

    /// A text with its four-byte length.
    fn block(out: &mut Vec<u8>, bytes: &[u8]) {
        out.extend_from_slice(&u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_le_bytes());
        out.extend_from_slice(bytes);
    }

    fn pack(out: &mut Vec<u8>, slot: u8, item: &MenuItem) -> Result<(), Error> {
        let name =
            u8::try_from(item.item.len()).map_err(|_| Error::new("an item name is too long"))?;
        let lines =
            u8::try_from(item.lore.len()).map_err(|_| Error::new("too many lore lines"))?;
        out.extend_from_slice(&[slot, item.count, name]);
        out.extend_from_slice(item.item.as_bytes());
        block(
            out,
            &item.name.as_ref().map(Text::to_wire).unwrap_or_default(),
        );
        out.push(lines);
        for line in &item.lore {
            block(out, &line.to_wire());
        }
        Ok(())
    }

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
                pack(&mut items, *slot, item)?;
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
