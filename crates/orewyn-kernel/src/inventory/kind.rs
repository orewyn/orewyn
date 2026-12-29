//! The kinds of blocks that hold items or open a screen.

use crate::kernel::store::EntityId;
use crate::model::OpenSlots;
use crate::model::item::{CAMPFIRE_SLOTS, CookingKind, ItemStack};

/// What a block with a screen is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A chest, barrel or shulker box: rows of 9. The text is its block entity type.
    Rows(&'static str),
    /// A shulker box.
    Shulker,
    Ender,
    Hopper,
    /// A dispenser or dropper.
    Grid(&'static str),
    Crafter,
    Furnace(CookingKind),
    Brewing,
    Crafting,
    Stonecutter,
    Cartography,
    Enchanting,
    Smithing,
    Grindstone,
    Loom,
    /// An anvil, chipped and damaged ones too.
    Anvil,
    /// A beacon: a payment slot that is the player's, and powers in the block entity.
    Beacon,
    /// A campfire or soul campfire, which has places but no screen.
    Campfire,
    /// A decorated pot, a chiseled bookshelf or a shelf: they hold items and have no screen.
    Pot,
    Bookshelf,
    Shelf,
    /// A jukebox: one disc, which plays; no screen.
    Jukebox,
    /// A lectern: one book, which its screen reads and no hopper moves.
    Lectern,
    /// The screen of a villager; no block.
    Merchant(EntityId),
    /// The screen of a mount: its saddle, its body slot and the columns of 3 slots of its
    /// chest; no block.
    Mount {
        columns: u8,
    },
    /// A menu of a plugin with slots that the player may fill; no block.
    Menu {
        slots: u8,
        open: OpenSlots,
    },
}

impl Kind {
    /// The kind of a block, by its name.
    pub(crate) fn of(block: &str) -> Option<Self> {
        let name = block.strip_prefix("minecraft:")?;
        Some(match name {
            "ender_chest" => Self::Ender,
            "trapped_chest" => Self::Rows("minecraft:trapped_chest"),
            "barrel" => Self::Rows("minecraft:barrel"),
            "hopper" => Self::Hopper,
            "dispenser" => Self::Grid("minecraft:dispenser"),
            "dropper" => Self::Grid("minecraft:dropper"),
            "crafter" => Self::Crafter,
            "furnace" => Self::Furnace(CookingKind::Smelting),
            "blast_furnace" => Self::Furnace(CookingKind::Blasting),
            "smoker" => Self::Furnace(CookingKind::Smoking),
            "brewing_stand" => Self::Brewing,
            "crafting_table" => Self::Crafting,
            "stonecutter" => Self::Stonecutter,
            "cartography_table" => Self::Cartography,
            "enchanting_table" => Self::Enchanting,
            "smithing_table" => Self::Smithing,
            "grindstone" => Self::Grindstone,
            "loom" => Self::Loom,
            "anvil" | "chipped_anvil" | "damaged_anvil" => Self::Anvil,
            "beacon" => Self::Beacon,
            "campfire" | "soul_campfire" => Self::Campfire,
            "decorated_pot" => Self::Pot,
            "chiseled_bookshelf" => Self::Bookshelf,
            "jukebox" => Self::Jukebox,
            "lectern" => Self::Lectern,
            _ if name.ends_with("_shelf") => Self::Shelf,
            _ if name.ends_with("shulker_box") => Self::Shulker,
            _ if name == "chest" || name.ends_with("_chest") => Self::Rows("minecraft:chest"),
            _ => return None,
        })
    }

    /// Whether it is a chest, of any wood or metal; not a barrel or an ender chest.
    pub(crate) fn is_chest(self) -> bool {
        matches!(
            self,
            Self::Rows("minecraft:chest" | "minecraft:trapped_chest")
        )
    }

    /// Whether a player can open it.
    pub(crate) const fn has_screen(self) -> bool {
        !matches!(
            self,
            Self::Campfire
                | Self::Furnace(CookingKind::Campfire)
                | Self::Pot
                | Self::Bookshelf
                | Self::Shelf
                | Self::Jukebox
        )
    }

    /// The block entity type and the slots of one block that plugins read and write; `None`
    /// for a kind that holds no items.
    pub(crate) fn slots(self) -> Option<(&'static str, u8)> {
        self.entity().filter(|e| e.1 > 0)
    }

    /// Whether each place of the block holds one item.
    pub(crate) const fn holds_one(self) -> bool {
        matches!(self, Self::Campfire | Self::Bookshelf | Self::Jukebox)
    }

    /// Refuses writes that would put a stack into a place that holds one item.
    pub(crate) fn check_counts(self, writes: &[(u8, Option<ItemStack>)]) -> Result<(), String> {
        let one = self.holds_one();
        let many = writes
            .iter()
            .any(|w| w.1.as_ref().is_some_and(|s| s.count > 1));
        if one && many {
            return Err("a slot of this block holds one item".to_owned());
        }
        Ok(())
    }

    /// The slots of one block of the kind, and its block entity type.
    pub(crate) const fn entity(self) -> Option<(&'static str, u8)> {
        match self {
            Self::Rows(id) => Some((id, 27)),
            Self::Shulker => Some(("minecraft:shulker_box", 27)),
            Self::Hopper => Some(("minecraft:hopper", 5)),
            Self::Grid(id) => Some((id, 9)),
            Self::Crafter => Some(("minecraft:crafter", 9)),
            Self::Pot => Some(("minecraft:decorated_pot", 1)),
            Self::Bookshelf => Some(("minecraft:chiseled_bookshelf", 6)),
            Self::Shelf => Some(("minecraft:shelf", 3)),
            Self::Jukebox => Some(("minecraft:jukebox", 1)),
            Self::Lectern => Some(("minecraft:lectern", 1)),
            Self::Furnace(CookingKind::Smelting) => Some(("minecraft:furnace", 3)),
            Self::Furnace(CookingKind::Blasting) => Some(("minecraft:blast_furnace", 3)),
            Self::Furnace(CookingKind::Smoking) => Some(("minecraft:smoker", 3)),
            Self::Brewing => Some(("minecraft:brewing_stand", 5)),
            Self::Beacon => Some(("minecraft:beacon", 0)),
            Self::Campfire | Self::Furnace(CookingKind::Campfire) =>
            {
                #[allow(clippy::cast_possible_truncation, reason = "four slots")]
                Some(("minecraft:campfire", CAMPFIRE_SLOTS as u8))
            }
            Self::Ender
            | Self::Crafting
            | Self::Stonecutter
            | Self::Cartography
            | Self::Enchanting
            | Self::Smithing
            | Self::Grindstone
            | Self::Loom
            | Self::Anvil
            | Self::Merchant(_)
            | Self::Mount { .. }
            | Self::Menu { .. } => None,
        }
    }
}
