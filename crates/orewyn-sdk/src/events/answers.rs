//! `orewyn:player/sign-answer` and `answer-refused`.

use super::decl::{REFUSE_FIELDS, event};
use alloc::string::String;

use super::Raised;
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// `orewyn:player/sign-answer`: what a player left in a sign editor that
/// [`Ctx::open_sign_editor`](crate::ctx::Ctx) opened. React to it. The host takes one answer
/// to each editor that it opened. A moderator can cancel it: then you hear
/// [`PlayerAnswerRefused`] instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerSignAnswer {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The ID of the plugin that opened the editor: compare it with your own.
    pub plugin: String,
    /// The plugin's number for the editor.
    pub editor: u32,
    /// The four lines, top first, without formatting codes.
    pub lines: [String; 4],
}

/// `orewyn:player/answer-refused`: a plugin refused what a player typed for a menu, dialog or
/// sign editor, so its answer never comes. React to it, and ask again if you still need one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerAnswerRefused {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The ID of the plugin that asked: compare it with your own.
    pub plugin: String,
    /// Which screen, with your number for it.
    pub screen: AnswerScreen,
}

/// The screen of a [`PlayerAnswerRefused`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AnswerScreen {
    /// The text field of a menu on an anvil screen. The player can type on.
    Menu(u32),
    /// A dialog. A click that closed it is used up.
    Dialog(u32),
    /// A sign editor, which is closed.
    Sign(u32),
}

event! {
    PlayerAnswerRefused => "orewyn:player/answer-refused";
    PlayerSignAnswer => "orewyn:player/sign-answer", REFUSE_FIELDS;
}

pub(super) fn refused(player: PlayerHandle, seq: u64, a: pe::AnswerRefused) -> Raised {
    Raised::PlayerAnswerRefused(PlayerAnswerRefused {
        player,
        seq,
        plugin: a.plugin,
        screen: match a.screen {
            pe::RefusedScreen::Menu(n) => AnswerScreen::Menu(n),
            pe::RefusedScreen::Dialog(n) => AnswerScreen::Dialog(n),
            pe::RefusedScreen::Sign(n) => AnswerScreen::Sign(n),
        },
    })
}
