//! What a client did in play, in neutral types: the one path for every
//! client event ([ADR 0132](../../../docs/adr/0132-client-events.md)).
//!
//! A new client event is a variant here, an arm in [`ClientAction::event`],
//! an entry in `wit/orewyn/player/events.toml`, a case of the WIT variant and
//! an SDK type. The queue, the raising and the ordering are shared.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::dialog::DialogAnswer;
use crate::model::interaction::{Dig, Payload, UseItem, UseOnBlock};
use crate::model::item::SlotClick;
use crate::model::item::{BookKind, PlaceRecipe};
use crate::model::menu::MenuId;
use crate::model::screen::{ContainerCraft, ContainerDrag, OpenedContainer};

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
    /// `orewyn:player/move`.
    Move(Movement),
    /// `orewyn:player/pong`: the answer to a ping.
    Pong(i32),
    /// The client opened the statistics screen. Not an event.
    RequestStatistics,
    /// `orewyn:player/swing`: the client swung its arm at nothing.
    Swing,
    /// `orewyn:player/attack`: a melee hit on another player, by its stable kernel ID.
    Attack {
        /// Who is hit.
        target: u64,
    },
    /// The client stopped using an item, such as lowering a shield. Not an event.
    ReleaseItem,
    /// `orewyn:player/dig`.
    Dig(Dig),
    /// `orewyn:player/use-on-block`.
    UseOnBlock(UseOnBlock),
    /// `orewyn:player/use-item`.
    UseItem(UseItem),
    /// `orewyn:player/held-slot`: the hotbar slot, 0 to 8.
    HeldSlot(u8),
    /// `orewyn:player/payload`.
    Payload(Payload),
    /// The creative client put an item in a slot of its inventory, or emptied it.
    /// Not an event: in creative mode the kernel keeps it, in any other it is refused.
    CreativeSlot {
        /// The slot of the player's inventory: 36 to 44 are the hotbar.
        slot: i16,
        /// The item.
        item: Option<CreativeItem>,
    },
    /// `orewyn:player/container-click`: a click on a slot of the inventory or of a container.
    ContainerClick(SlotClick),
    /// `orewyn:player/container-open`: a block's screen is about to open. The kernel raises
    /// this and the three below when a plugin watches them, not the client.
    ContainerOpen([i32; 3]),
    /// `orewyn:player/container-craft`: a click is about to take what a grid or a station
    /// made.
    ContainerCraft(ContainerCraft),
    /// `orewyn:player/container-drag`: a drag is about to put items in several slots.
    ContainerDrag(ContainerDrag),
    /// `orewyn:player/container-close`: a container's screen closed.
    ContainerClose(OpenedContainer),
    /// A click on a recipe of the recipe book. Plugins see it as a `container-click` on
    /// the first slot that it fills.
    PlaceRecipe(PlaceRecipe),
    /// A recipe book was opened, closed or filtered. Not an event.
    BookSettings {
        /// Which book.
        book: BookKind,
        /// Whether it is open.
        open: bool,
        /// Whether it shows only what can be made.
        filtering: bool,
    },
    /// The player looked at a recipe of the book. Not an event.
    RecipeSeen(u32),
    /// A button of a screen, such as a recipe of the stonecutter. Not an event.
    ContainerButton {
        /// The window.
        window: i32,
        /// Which button.
        button: i32,
    },
    /// The client closed an inventory screen. Not an event.
    ContainerClosed(i32),
    /// The off hand key with no screen open. Not an event.
    SwapHands,
    /// The drop key with no screen open: one item of the held stack, or all of it. The client
    /// took it out on its own, so the kernel sends the inventory again. Not an event.
    Drop {
        /// Whether the whole stack goes.
        all: bool,
    },
    /// The pick key on a block: select its item, or in creative mode add it.
    PickBlock {
        /// The block.
        pos: [i32; 3],
        /// Whether a creative client asks for the block entity's data too.
        data: bool,
    },
    /// `orewyn:player/menu-click`: a click on a slot of an open menu.
    MenuClick(MenuClick),
    /// `orewyn:player/menu-closed`: the client's menu closed.
    MenuClosed(MenuId),
    /// `orewyn:player/dialog-answer`: a button of a plugin's dialog.
    DialogAnswer(DialogAnswer),
    /// `orewyn:player/chat`: a chat message, as typed. It is never read as markup.
    Chat(String),
    /// `orewyn:player/command`: a command line, without its `/`.
    Command(String),
    /// A spectator clicked an entity, to view through it. Not an event.
    Spectate(Uuid),
    /// A spectator picked an entity in the spectator menu, to go there. Not an event.
    TeleportToEntity(Uuid),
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
            Self::Move(_) => Some("orewyn:player/move"),
            Self::Pong(_) => Some("orewyn:player/pong"),
            Self::Swing => Some("orewyn:player/swing"),
            Self::Attack { .. } => Some("orewyn:player/attack"),
            Self::Dig(_) => Some("orewyn:player/dig"),
            Self::UseOnBlock(_) => Some("orewyn:player/use-on-block"),
            Self::UseItem(_) => Some("orewyn:player/use-item"),
            Self::HeldSlot(_) => Some("orewyn:player/held-slot"),
            Self::Payload(_) => Some("orewyn:player/payload"),
            Self::MenuClick(_) => Some("orewyn:player/menu-click"),
            Self::MenuClosed(_) => Some("orewyn:player/menu-closed"),
            Self::DialogAnswer(_) => Some("orewyn:player/dialog-answer"),
            Self::ContainerClick(_) | Self::PlaceRecipe(_) => Some("orewyn:player/container-click"),
            Self::ContainerOpen(_) => Some("orewyn:player/container-open"),
            Self::ContainerCraft(_) => Some("orewyn:player/container-craft"),
            Self::ContainerDrag(_) => Some("orewyn:player/container-drag"),
            Self::ContainerClose(_) => Some("orewyn:player/container-close"),
            Self::Chat(_) => Some("orewyn:player/chat"),
            Self::Command(_) => Some("orewyn:player/command"),
            Self::Confirmed(_)
            | Self::RequestStatistics
            | Self::Suggest { .. }
            | Self::CreativeSlot { .. }
            | Self::ContainerClosed(_)
            | Self::ContainerButton { .. }
            | Self::BookSettings { .. }
            | Self::RecipeSeen(_)
            | Self::SwapHands
            | Self::Drop { .. }
            | Self::Spectate(_)
            | Self::TeleportToEntity(_)
            | Self::ReleaseItem
            | Self::PickBlock { .. } => None,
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
