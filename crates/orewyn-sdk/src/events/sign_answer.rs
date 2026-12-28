//! `orewyn:player/sign-answer`.

use super::decl::event;
use alloc::string::String;

use crate::handles::PlayerHandle;

/// `orewyn:player/sign-answer`: what a player left in a sign editor that
/// [`Ctx::open_sign_editor`](crate::ctx::Ctx) opened. React to it. The host takes one answer
/// to each editor that it opened.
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

event! {
    PlayerSignAnswer => "orewyn:player/sign-answer";
}
