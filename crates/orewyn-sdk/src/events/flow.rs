//! `orewyn:world/item-flow`: where items come from and where they go.

use alloc::string::String;
use alloc::string::ToString;
use core::fmt::Write as _;

use super::{Event, Raised};

/// Who holds items.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ItemOwner {
    /// A player, by UUID with hyphens: the inventory, ender chest, cursor, open station and
    /// plugin menu.
    Player(String),
    /// An entity, by UUID with hyphens: a dropped item, a projectile, a minecart, an armour
    /// stand or an item frame.
    Entity(String),
    /// A block that holds items, in the world of the event.
    Block {
        /// East.
        x: i32,
        /// Up.
        y: i32,
        /// South.
        z: i32,
    },
}

/// Why items went where they did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ItemCause {
    /// From one owner to another, such as by a click or a hopper.
    Moved,
    /// A player picked it up from an entity.
    PickedUp,
    /// From a player to an entity.
    Dropped,
    /// A player died.
    Death,
    /// None of the others.
    Other,
    /// It came into memory with its owner: a chunk loaded or a player joined. The first
    /// events after a plugin starts to listen have it for all that is there.
    Loaded,
    /// It left memory with its owner, and still exists.
    Unloaded,
    /// A block that broke dropped it.
    Mined,
    /// A loot table gave it.
    Loot,
    /// A craft made it, or used it up.
    Crafted,
    /// A furnace or a campfire made it, or used it up.
    Smelted,
    /// A player used it up: placed, ate, shot or wore it out.
    Used,
    /// A command gave or took it.
    Command,
    /// A plugin gave, took or set it.
    Plugin,
    /// A creative player made it or threw it away.
    Creative,
    /// It lay too long.
    Despawned,
    /// It burnt, blew up or was struck.
    Destroyed,
}

/// In the order of the host's numbers.
const CAUSES: [ItemCause; 17] = [
    ItemCause::Moved,
    ItemCause::PickedUp,
    ItemCause::Dropped,
    ItemCause::Death,
    ItemCause::Other,
    ItemCause::Loaded,
    ItemCause::Unloaded,
    ItemCause::Mined,
    ItemCause::Loot,
    ItemCause::Crafted,
    ItemCause::Smelted,
    ItemCause::Used,
    ItemCause::Command,
    ItemCause::Plugin,
    ItemCause::Creative,
    ItemCause::Despawned,
    ItemCause::Destroyed,
];

/// `orewyn:world/item-flow`: items of one kind were made (`from` is `None`), destroyed (`to` is
/// `None`) or moved from one owner to another. The sum of all events is what the owners
/// hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemFlow {
    /// The item's ID, such as `minecraft:bread`.
    pub item: String,
    /// How many.
    pub count: u32,
    /// A hash of the changed components, such as a custom name or enchantments. 0 when no component
    /// changed. Damage does not count.
    pub components: u64,
    /// Who held them. `None` for items that are new.
    pub from: Option<ItemOwner>,
    /// Who holds them now. `None` for items that are gone.
    pub to: Option<ItemOwner>,
    /// Why.
    pub cause: ItemCause,
}

fn uuid(bytes: &[u8; 16]) -> String {
    let mut out = String::with_capacity(36);
    for (i, byte) in bytes.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            out.push('-');
        }
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// One owner from the start of `payload`, and the rest.
fn owner(payload: &[u8]) -> Option<(Option<ItemOwner>, &[u8])> {
    let (tag, rest) = payload.split_first()?;
    match tag {
        0 => Some((None, rest)),
        1 | 2 => {
            let (bytes, rest) = rest.split_first_chunk::<16>()?;
            let id = uuid(bytes);
            let owner = if *tag == 1 {
                ItemOwner::Player(id)
            } else {
                ItemOwner::Entity(id)
            };
            Some((Some(owner), rest))
        }
        3 => {
            let (x, rest) = rest.split_first_chunk::<4>()?;
            let (y, rest) = rest.split_first_chunk::<4>()?;
            let (z, rest) = rest.split_first_chunk::<4>()?;
            let [x, y, z] = [x, y, z].map(|c| i32::from_le_bytes(*c));
            Some((Some(ItemOwner::Block { x, y, z }), rest))
        }
        _ => None,
    }
}

impl ItemFlow {
    pub(crate) fn from_payload(payload: &[u8]) -> Option<Self> {
        let (cause, rest) = payload.split_first()?;
        let (count, rest) = rest.split_first_chunk::<4>()?;
        let (components, rest) = rest.split_first_chunk::<8>()?;
        let (from, rest) = owner(rest)?;
        let (to, item) = owner(rest)?;
        Some(Self {
            item: core::str::from_utf8(item).ok()?.to_string(),
            count: u32::from_le_bytes(*count),
            components: u64::from_le_bytes(*components),
            from,
            to,
            cause: *CAUSES.get(usize::from(*cause))?,
        })
    }
}

impl Event for ItemFlow {
    const NAME: &'static str = "orewyn:world/item-flow";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::ItemFlow(e) => Some(e),
            _ => None,
        }
    }
}
