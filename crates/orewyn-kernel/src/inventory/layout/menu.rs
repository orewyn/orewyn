//! The menu name and title of each kind of screen.

use crate::model::Text;

use super::Open;
use crate::kernel::inventory::Holding;
use crate::kernel::inventory::container::Kind;

/// The screen's name in the menu registry and its title. The edge looks up the ID, so no
/// number is written by hand.
///
/// `ponytail:` the titles are English text and not the client's translation. Upgrade path: a
/// translated text in the model.
pub(crate) fn menu(open: &Open) -> (&'static str, Text) {
    use crate::model::item::CookingKind;
    let (name, title) = match open.kind {
        Kind::Rows(_) if open.at.len() == 2 => ("generic_9x6", "Large Chest"),
        Kind::Rows(_) if matches!(open.vehicle, Some(Holding::Boat(_))) => {
            ("generic_9x3", "Boat with Chest")
        }
        Kind::Rows(_) if open.vehicle.is_some() => ("generic_9x3", "Minecart with Chest"),
        Kind::Hopper if open.vehicle.is_some() => ("hopper", "Minecart with Hopper"),
        Kind::Rows("minecraft:barrel") => ("generic_9x3", "Barrel"),
        Kind::Rows(_) => ("generic_9x3", "Chest"),
        Kind::Ender => ("generic_9x3", "Ender Chest"),
        Kind::Shulker => ("shulker_box", "Shulker Box"),
        Kind::Hopper => ("hopper", "Item Hopper"),
        Kind::Grid("minecraft:dropper") => ("generic_3x3", "Dropper"),
        Kind::Grid(_) => ("generic_3x3", "Dispenser"),
        Kind::Crafter => ("crafter_3x3", "Crafter"),
        Kind::Furnace(CookingKind::Smelting) => ("furnace", "Furnace"),
        Kind::Furnace(CookingKind::Blasting) => ("blast_furnace", "Blast Furnace"),
        Kind::Furnace(CookingKind::Smoking) => ("smoker", "Smoker"),
        Kind::Crafting => ("crafting", "Crafting"),
        Kind::Stonecutter => ("stonecutter", "Stonecutter"),
        Kind::Cartography => ("cartography_table", "Cartography Table"),
        Kind::Enchanting => ("enchantment", "Enchant"),
        Kind::Smithing => ("smithing", "Upgrade Gear"),
        Kind::Grindstone => ("grindstone", "Repair & Disenchant"),
        Kind::Loom => ("loom", "Loom"),
        Kind::Anvil => ("anvil", "Repair & Name"),
        Kind::Brewing => ("brewing_stand", "Brewing Stand"),
        Kind::Beacon => ("beacon", "Beacon"),
        Kind::Lectern => ("lectern", "Lectern"),
        // The villager's job is the title, which heading fills in.
        Kind::Merchant(_) => ("merchant", "Villager"),
        // No screen opens for a campfire.
        // Blocks without a screen never ask for one.
        Kind::Campfire
        | Kind::Furnace(CookingKind::Campfire)
        | Kind::Pot
        | Kind::Bookshelf
        | Kind::Shelf
        | Kind::Jukebox => ("generic_9x3", "Campfire"),
        // Its own packet opens it, and the client titles it with the name of the mount.
        Kind::Mount { .. } => ("mount", "Mount"),
        // The menu itself names its screen and title.
        Kind::Menu { .. } => ("generic_9x3", "Menu"),
    };
    (name, Text::plain(title))
}
