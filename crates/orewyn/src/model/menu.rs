//! A menu that a plugin shows a player: a chest screen with named items
//! ([ADR 0128](../../../docs/adr/0128-plugin-menus.md)). A menu is not an
//! inventory: a click never moves an item.

use crate::model::text::Text;

/// The most rows of 9 slots that a menu has.
pub const MENU_ROWS: u8 = 6;

/// A menu as one player sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    /// Which menu of which plugin it is.
    pub id: MenuId,
    /// Rows of 9 slots, 1 to [`MENU_ROWS`].
    pub rows: u8,
    /// The title.
    pub title: Text,
    /// The items, at most one in a slot.
    pub items: Vec<MenuItem>,
}

/// The identity of a menu: each plugin numbers its own menus.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MenuId {
    /// The plugin ID.
    pub plugin: String,
    /// The plugin's number for the menu.
    pub number: u32,
}

/// One item of a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    /// The slot, 0 at the top left.
    pub slot: u8,
    /// How many, 1 to 99.
    pub count: u8,
    /// The ID in the item registry.
    pub item: i32,
    /// The display name; `None` keeps the vanilla name.
    pub name: Option<Text>,
    /// The lines below the name.
    pub lore: Vec<Text>,
}
