//! What a client did in play, in neutral types: the one path for every
//! client event ([ADR 0132](../../../docs/adr/0132-client-events.md)).
//!
//! A new client event is a variant here, an arm in [`ClientAction::event`],
//! an entry in `wit/loam/player/events.toml`, a case of the WIT variant and
//! an SDK type. The queue, the raising and the ordering are shared.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::interaction::{Dig, Payload, UseItem, UseOnBlock};
use crate::item::SlotClick;
use crate::menu::MenuId;

/// One movement packet. A packet that only turns has no position, one that
/// only moves has no rotation, and one that only reports flags has neither.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Movement {
    /// The new position `[x, y, z]`, finite.
    pub position: Option<[f64; 3]>,
    /// The new look direction `[yaw, pitch]`, finite.
    pub rotation: Option<[f32; 2]>,
    /// The client says it stands on the ground.
    pub on_ground: bool,
    /// The client says it pushes against a wall.
    pub horizontal_collision: bool,
}

/// A click on a slot of a menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct MenuClick {
    /// Which menu.
    pub menu: MenuId,
    /// The slot, 0 at the top left.
    pub slot: u8,
    /// The mouse button: 0 left, 1 right.
    pub button: u8,
    /// Whether the player held shift.
    pub shift: bool,
}

/// An item that a creative client sends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct CreativeItem {
    /// The ID in the item registry.
    pub item: i32,
    /// How many.
    pub count: i32,
    /// The `damage` component.
    pub damage: u32,
    /// The other components that the edge understands, as a network NBT compound.
    pub components: Vec<u8>,
}

/// Something a client did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClientAction {
    /// `loam:player/move`.
    Move(Movement),
    /// `loam:player/pong`: the answer to a ping.
    Pong(i32),
    /// `loam:player/swing`: the client swung its arm at nothing.
    Swing,
    /// `loam:player/dig`.
    Dig(Dig),
    /// `loam:player/use-on-block`.
    UseOnBlock(UseOnBlock),
    /// `loam:player/use-item`.
    UseItem(UseItem),
    /// `loam:player/held-slot`: the hotbar slot, 0 to 8.
    HeldSlot(u8),
    /// `loam:player/payload`.
    Payload(Payload),
    /// The creative client put an item in a slot of its inventory, or emptied it.
    /// Not an event: in creative mode the kernel keeps it, in any other it is refused.
    CreativeSlot {
        /// The slot of the player's inventory: 36 to 44 are the hotbar.
        slot: i16,
        /// The item.
        item: Option<CreativeItem>,
    },
    /// `loam:player/container-click`: a click on a slot of the inventory or of a container.
    ContainerClick(SlotClick),
    /// The client closed an inventory screen. Not an event.
    ContainerClosed(i32),
    /// The off hand key with no screen open. Not an event.
    SwapHands,
    /// The drop key with no screen open. The client took the item out on its own, so the
    /// kernel sends the inventory again. Not an event.
    Drop,
    /// `loam:player/menu-click`: a click on a slot of an open menu.
    MenuClick(MenuClick),
    /// `loam:player/menu-closed`: the client's menu closed.
    MenuClosed(MenuId),
    /// `loam:player/chat`: a chat message, as typed. It is never read as markup.
    Chat(String),
    /// `loam:player/command`: a command line, without its `/`.
    Command(String),
    /// The client asks for completions. Not an event: the kernel answers.
    Suggest {
        /// The ID that the answer carries.
        id: i32,
        /// The line that is being typed.
        line: String,
    },
    /// The client confirmed its `n`th teleport that the kernel ordered.
    /// Not an event: the kernel uses it to take moves again after a setback.
    Confirmed(u32),
}

impl ClientAction {
    /// The event that plugins subscribe to, if this action raises one.
    #[must_use]
    pub const fn event(&self) -> Option<&'static str> {
        match self {
            Self::Move(_) => Some("loam:player/move"),
            Self::Pong(_) => Some("loam:player/pong"),
            Self::Swing => Some("loam:player/swing"),
            Self::Dig(_) => Some("loam:player/dig"),
            Self::UseOnBlock(_) => Some("loam:player/use-on-block"),
            Self::UseItem(_) => Some("loam:player/use-item"),
            Self::HeldSlot(_) => Some("loam:player/held-slot"),
            Self::Payload(_) => Some("loam:player/payload"),
            Self::MenuClick(_) => Some("loam:player/menu-click"),
            Self::MenuClosed(_) => Some("loam:player/menu-closed"),
            Self::ContainerClick(_) => Some("loam:player/container-click"),
            Self::Chat(_) => Some("loam:player/chat"),
            Self::Command(_) => Some("loam:player/command"),
            Self::Confirmed(_)
            | Self::Suggest { .. }
            | Self::CreativeSlot { .. }
            | Self::ContainerClosed(_)
            | Self::SwapHands
            | Self::Drop => None,
        }
    }

    fn is_finite(&self) -> bool {
        match self {
            Self::Move(m) => {
                m.position.is_none_or(|p| p.iter().all(|v| v.is_finite()))
                    && m.rotation.is_none_or(|r| r.iter().all(|v| v.is_finite()))
            }
            Self::UseOnBlock(u) => u.cursor.iter().all(|v| v.is_finite()),
            Self::UseItem(u) => u.rotation.iter().all(|v| v.is_finite()),
            _ => true,
        }
    }
}

/// An action of one player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Acted {
    /// Who.
    pub uuid: Uuid,
    /// What.
    pub action: ClientAction,
}

// NaN and infinity never get in (see `new`), so equality is total.
impl Eq for Movement {}
impl Eq for UseOnBlock {}
impl Eq for UseItem {}
impl Eq for ClientAction {}
impl Eq for Acted {}

impl Acted {
    /// An action, or `None` when a value is not finite: such a position has
    /// no section.
    #[must_use]
    pub fn new(uuid: Uuid, action: ClientAction) -> Option<Self> {
        action.is_finite().then_some(Self { uuid, action })
    }
}
