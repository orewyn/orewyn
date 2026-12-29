//! What a client did in play, in neutral types: the one path for every
//! client event ([ADR-0103](../../../docs/adr/ADR-0103-client-events.md)).
//!
//! A new client event is a variant here, an arm in [`ClientAction::event`],
//! an entry in `wit/orewyn/player/events.toml`, a case of the WIT variant and
//! an SDK type. The queue, the raising and the ordering are shared.

mod acted;
mod asks;
mod events;

pub use acted::Acted;
pub use asks::{CommandSuggest, CustomClick, SignCommand};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::Movement;
use crate::model::PackAnswer;
use crate::model::dialog::DialogAnswer;
use crate::model::interaction::{Dig, Hand, Payload, UseItem, UseOnBlock};
use crate::model::item::{BookKind, PlaceRecipe, SlotClick};
use crate::model::menu::{MenuClick, MenuId, MenuText, MenuTrade};
use crate::model::screen::{ContainerCraft, ContainerDrag, OpenedContainer};
use crate::model::text::MessageClick;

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
    /// `orewyn:player/vehicle-move`: the client moved the vehicle that it steers.
    VehicleMove(Box<crate::model::VehicleMove>),
    /// `orewyn:player/pong`: the answer to a ping.
    Pong(i32),
    /// The client opened the statistics screen. Not an event.
    RequestStatistics,
    /// The button of the death screen. Not an event.
    Respawn,
    /// `orewyn:player/swing`: the client swung its arm at nothing.
    Swing,
    /// `orewyn:player/attack`: a melee hit on a player or an entity, by its stable kernel ID.
    Attack {
        /// Who is hit.
        target: u64,
    },
    /// `orewyn:player/interact-entity`: a player used a player or an entity, by its stable
    /// kernel ID.
    UseEntity {
        /// What is used.
        target: u64,
        /// With which hand.
        hand: Hand,
    },
    /// The client stopped using an item, such as lowering a shield. Not an event.
    ReleaseItem,
    /// The attack key with a spear: a stab along the look. Not an event.
    Stab,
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
    /// `orewyn:player/container-craft`: a click is about to take what a grid or a station made.
    ContainerCraft(ContainerCraft),
    /// `orewyn:player/container-drag`: a drag is about to put items in several slots.
    ContainerDrag(ContainerDrag),
    /// `orewyn:player/container-close`: a container's screen closed.
    ContainerClose(OpenedContainer),
    /// A click in the recipe book. Plugins see a `container-click` on the first filled slot.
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
    /// The offer picked in a villager's list, from 0. Not an event.
    SelectTrade(u32),
    /// The player scrolled to a stack in a bundle of the open screen. Not an event.
    SelectInBundle {
        /// The slot of the screen that holds the bundle.
        slot: i32,
        /// The stack in the bundle; -1 for none.
        index: i32,
    },
    /// The text of the name field of an anvil block. Not an event.
    AnvilName(String),
    /// The powers chosen on a beacon's screen. Not an event.
    SetBeacon {
        /// The first power.
        primary: Option<crate::model::Effect>,
        /// The second power.
        secondary: Option<crate::model::Effect>,
    },
    /// Done on a test block's screen. Not an event.
    SetTestBlock {
        /// The block.
        pos: [i32; 3],
        /// Its new mode.
        mode: crate::model::TestBlockMode,
        /// Its new message.
        message: String,
    },
    /// A button of a test instance block's screen. Not an event.
    TestInstance {
        /// The block.
        pos: [i32; 3],
        /// The button.
        action: crate::model::TestAction,
        /// What the screen holds.
        data: Box<crate::model::TestInstance>,
    },
    /// A button of a structure block's screen. Not an event.
    SetStructureBlock(Box<crate::model::StructureSubmit>),
    /// A player saved or signed a book. Not an event: the kernel raises `edit-book`.
    EditBook {
        /// The hotbar slot, 0 to 8, or 40 for the off hand.
        slot: i32,
        /// The text of each page.
        pages: Vec<String>,
        /// Set when the book is signed.
        title: Option<String>,
    },
    /// What the sign editor sends. Not an event.
    SignText(Box<crate::model::SignSubmit>),
    /// What a jigsaw block's screen sends. Not an event.
    Jigsaw(Box<crate::model::JigsawScreen>),
    /// A slot of a crafter's screen was switched on or off. Not an event.
    ContainerSlotState {
        /// The window.
        window: i32,
        /// Which of the nine slots.
        slot: i32,
        /// Whether it takes items again.
        enabled: bool,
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
    /// `orewyn:player/command-suggest`: a plugin completes an argument of its command.
    CommandSuggest(Box<CommandSuggest>),
    /// `orewyn:player/menu-click`: a click on a slot of an open menu.
    MenuClick(MenuClick),
    /// `orewyn:player/menu-text`: the text of an anvil menu changed.
    MenuText(MenuText),
    /// `orewyn:player/menu-closed`: the client's menu closed.
    MenuClosed(MenuId),
    /// `orewyn:player/menu-trade`: the player took an offer of a plugin's trade screen.
    MenuTrade(MenuTrade),
    /// `orewyn:player/dialog-answer`: a button of a plugin's dialog.
    DialogAnswer(DialogAnswer),
    /// `orewyn:player/message-click`: a click in a plugin's message.
    MessageClick(MessageClick),
    /// `orewyn:player/resource-pack`: the status of a plugin's pack.
    ResourcePack(PackAnswer),
    /// `orewyn:player/chat`: a chat message, as typed. It is never read as markup.
    Chat(crate::model::ChatMessage),
    /// `orewyn:player/command`: a command line, without its `/`.
    Command(String),
    /// `orewyn:player/command` of a click on a sign, which the kernel raises.
    SignCommand(SignCommand),
    /// `orewyn:player/custom-click`: a `custom` click event of a sign, a dialog or a text.
    CustomClick(CustomClick),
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
    /// `orewyn:player/connection`: what the connection did since the last tick. The kernel
    /// takes it from the edge's counts, once a tick.
    Connection(crate::model::health::ConnectionHealth),
    /// `orewyn:player/sign-answer`: what was typed in a plugin's sign editor.
    SignAnswer(Box<crate::model::SignAnswer>),
    /// `orewyn:player/set-command`: a command block's or command cart's screen.
    SetCommand(Box<crate::model::CommandSet>),
}

// NaN and infinity never get in (see `new`), so equality is total.
impl Eq for UseOnBlock {}
impl Eq for UseItem {}
impl Eq for ClientAction {}
