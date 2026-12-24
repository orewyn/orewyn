//! The menu ID and title of each kind of screen.

use crate::model::Text;

use super::Open;
use crate::kernel::inventory::container::Kind;

/// The screen's ID in the menu registry and its title.
///
/// `ponytail:` the titles are English text and not the client's translation. Upgrade path: a
/// translated text in the model.
pub(crate) fn menu(open: &Open) -> (i32, Text) {
    use crate::model::item::CookingKind;
    let (id, title) = match open.kind {
        Kind::Rows(_) if open.at.len() == 2 => (5, "Large Chest"),
        Kind::Rows(_) if open.cart.is_some() => (2, "Minecart with Chest"),
        Kind::Hopper if open.cart.is_some() => (17, "Minecart with Hopper"),
        Kind::Rows("minecraft:barrel") => (2, "Barrel"),
        Kind::Rows(_) => (2, "Chest"),
        Kind::Ender => (2, "Ender Chest"),
        Kind::Shulker => (21, "Shulker Box"),
        Kind::Hopper => (17, "Item Hopper"),
        Kind::Grid("minecraft:dropper") => (6, "Dropper"),
        Kind::Grid(_) => (6, "Dispenser"),
        Kind::Crafter => (7, "Crafter"),
        Kind::Furnace(CookingKind::Smelting) => (15, "Furnace"),
        Kind::Furnace(CookingKind::Blasting) => (11, "Blast Furnace"),
        Kind::Furnace(CookingKind::Smoking) => (23, "Smoker"),
        Kind::Crafting => (13, "Crafting"),
        Kind::Stonecutter => (25, "Stonecutter"),
        Kind::Cartography => (24, "Cartography Table"),
        Kind::Enchanting => (14, "Enchant"),
        Kind::Smithing => (22, "Upgrade Gear"),
        Kind::Brewing => (12, "Brewing Stand"),
        Kind::Beacon => (9, "Beacon"),
        // No screen opens for a campfire.
        // Blocks without a screen never ask for one.
        Kind::Campfire
        | Kind::Furnace(CookingKind::Campfire)
        | Kind::Pot
        | Kind::Bookshelf
        | Kind::Shelf
        | Kind::Jukebox => (2, "Campfire"),
    };
    (id, Text::plain(title))
}
