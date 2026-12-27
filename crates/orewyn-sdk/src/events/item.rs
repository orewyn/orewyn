//! `orewyn:player/drop-item`: a player is about to drop an item. The player uses the drop key,
//! clicks outside the screen or over a slot, or takes it out of a creative inventory. A cancel
//! keeps the item where it was.

use super::decisions::{Cancellable, FieldDef, Kind, Rule};
use super::{Event, Raised};
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;
use alloc::string::String;

/// `orewyn:player/drop-item`: a player is about to drop an item. The player uses the drop key,
/// clicks outside the screen or over a slot, or takes it out of a creative inventory. A cancel
/// keeps the item where it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerDropItem {
    /// The player.
    pub player: PlayerHandle,
    /// The item's ID, such as `minecraft:bread`.
    pub item: String,
    /// How many are dropped.
    pub count: u8,
}

/// `orewyn:player/pickup-item`: a player is about to pick up an item that lies on the ground, an
/// arrow or a trident. A cancel leaves it there, and the player is not asked about it again for
/// half a second.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerPickupItem {
    /// The player.
    pub player: PlayerHandle,
    /// The item's ID.
    pub item: String,
    /// How many lie there. Fewer are taken if the inventory has no room for all.
    pub count: u8,
}

/// `orewyn:player/consume-item`: a player has finished eating or drinking. A cancel keeps the
/// item, the food bar and the effects as they were.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerConsumeItem {
    /// The player.
    pub player: PlayerHandle,
    /// The item's ID.
    pub item: String,
    /// Always 1.
    pub count: u8,
}

/// `orewyn:player/damage-item`: an item is about to lose durability. A cancel keeps it
/// unharmed, and so unbroken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerDamageItem {
    /// The player.
    pub player: PlayerHandle,
    /// The item's ID.
    pub item: String,
    /// The durability that it loses, after Unbreaking.
    pub damage: u32,
    /// Whether that breaks it.
    pub breaks: bool,
}

/// The fields of the four events: each has only `cancel`.
pub const ITEM_FIELDS: &[FieldDef] = &[FieldDef {
    field: "cancel",
    rule: Rule::Veto,
    kinds: &[Kind::Allow, Kind::Cancel],
}];

macro_rules! item_event {
    ($event:ident, $name:literal) => {
        impl Event for $event {
            const NAME: &'static str = $name;

            fn from_raised(raised: &Raised) -> Option<&Self> {
                match raised {
                    Raised::$event(e) => Some(e),
                    _ => None,
                }
            }
        }

        impl Cancellable for $event {
            const FIELDS: &'static [FieldDef] = ITEM_FIELDS;
        }
    };
}

item_event!(PlayerDropItem, "orewyn:player/drop-item");
item_event!(PlayerPickupItem, "orewyn:player/pickup-item");
item_event!(PlayerConsumeItem, "orewyn:player/consume-item");
item_event!(PlayerDamageItem, "orewyn:player/damage-item");

pub(super) fn drop_item(r: pe::ItemRequest) -> Raised {
    Raised::PlayerDropItem(PlayerDropItem {
        player: PlayerHandle::from_wit(r.player),
        item: r.item,
        count: r.count,
    })
}

pub(super) fn pickup_item(r: pe::ItemRequest) -> Raised {
    Raised::PlayerPickupItem(PlayerPickupItem {
        player: PlayerHandle::from_wit(r.player),
        item: r.item,
        count: r.count,
    })
}

pub(super) fn consume_item(r: pe::ItemRequest) -> Raised {
    Raised::PlayerConsumeItem(PlayerConsumeItem {
        player: PlayerHandle::from_wit(r.player),
        item: r.item,
        count: r.count,
    })
}

pub(super) fn damage_item(r: pe::ItemDamageRequest) -> Raised {
    Raised::PlayerDamageItem(PlayerDamageItem {
        player: PlayerHandle::from_wit(r.player),
        item: r.item,
        damage: r.damage,
        breaks: r.breaks,
    })
}
