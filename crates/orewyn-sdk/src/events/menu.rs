//! The events of what a player does on a plugin's menu.

use super::decl::{REFUSE_FIELDS, event};
use alloc::string::String;

use super::{PlayerSwing, Raised};
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// `orewyn:player/menu-click`: a click on a slot of a menu. React to it. The click moved no item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerMenuClick {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The ID of the plugin that opened the menu: compare it with your own.
    pub plugin: String,
    /// The plugin's number for the menu.
    pub menu: u32,
    /// The slot, 0 at the top left.
    pub slot: u8,
    /// The mouse button: 0 left, 1 right.
    pub button: u8,
    /// Whether the player held shift.
    pub shift: bool,
}

/// `orewyn:player/menu-text`: a player typed in the text field of a menu on an
/// anvil screen. React to it. A moderator can cancel it: then the plugin that opened the menu
/// hears [`PlayerAnswerRefused`](super::PlayerAnswerRefused) instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerMenuText {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The ID of the plugin that opened the menu: compare it with your own.
    pub plugin: String,
    /// The plugin's number for the menu.
    pub menu: u32,
    /// The whole text of the field.
    pub text: String,
}

/// `orewyn:player/menu-closed`: the player closed a menu, another menu took its
/// place or the player changed worlds. React to it. Your own
/// [`close_menu`](crate::Ctx::close_menu) raises nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerMenuClosed {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The ID of the plugin that opened the menu.
    pub plugin: String,
    /// The plugin's number for the menu.
    pub menu: u32,
}

/// `orewyn:player/menu-trade`: a player bought on a trade screen of
/// [`open_trades`](crate::Ctx::open_trades). React to it. The items have moved already.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerMenuTrade {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The ID of the plugin that opened the screen.
    pub plugin: String,
    /// The plugin's number for the menu.
    pub menu: u32,
    /// The offer, 0 first.
    pub offer: u8,
    /// How often it was taken: more than 1 for a shift-click.
    pub times: u16,
}

event! {
    PlayerMenuTrade => "orewyn:player/menu-trade";
    PlayerMenuClick => "orewyn:player/menu-click";
    PlayerMenuClosed => "orewyn:player/menu-closed";
    PlayerMenuText => "orewyn:player/menu-text", REFUSE_FIELDS;
}

/// The event of one menu action.
pub(super) fn raised(player: PlayerHandle, seq: u64, action: pe::ClientAction) -> Raised {
    match action {
        pe::ClientAction::MenuClick(m) => Raised::PlayerMenuClick(PlayerMenuClick {
            player,
            seq,
            plugin: m.plugin,
            menu: m.menu,
            slot: m.slot,
            button: m.button,
            shift: m.shift,
        }),
        pe::ClientAction::MenuClosed(m) => Raised::PlayerMenuClosed(PlayerMenuClosed {
            player,
            seq,
            plugin: m.plugin,
            menu: m.menu,
        }),
        pe::ClientAction::MenuText(m) => Raised::PlayerMenuText(PlayerMenuText {
            player,
            seq,
            plugin: m.plugin,
            menu: m.menu,
            text: m.text,
        }),
        pe::ClientAction::MenuTrade(m) => Raised::PlayerMenuTrade(PlayerMenuTrade {
            player,
            seq,
            plugin: m.plugin,
            menu: m.menu,
            offer: m.offer,
            times: m.times,
        }),
        // The caller passes only the menu's actions above.
        _ => Raised::PlayerSwing(PlayerSwing {
            player,
            seq,
            item: None,
        }),
    }
}
