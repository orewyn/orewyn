//! Commands: write a method, get a command.
//!
//! `#[orewyn::command]` in a `#[orewyn::handlers]` block turns a method into a
//! command. The instance does the rest: it checks what the player typed,
//! completes it in the client, shows the command in `/help` only to players
//! who may run it, and calls the method with typed arguments. What the method
//! returns is sent back to the player.
//!
//! ```text
//! /// Goes to a place.
//! #[orewyn::command("warp <place:spawn|arena>")]
//! fn warp(&mut self, ctx: &mut Ctx, cmd: &Command, place: &str) -> Text { .. }
//!
//! /// Adds a warp where you stand.
//! #[orewyn::command("warp add <name:word>", level = 2)]
//! fn add(&mut self, ctx: &mut Ctx, cmd: &Command, name: &str) -> Result<Text, Error> { .. }
//! ```
//!
//! An `Err` that a command returns is shown in red:
//!
//! ```
//! use orewyn::cmd::IntoReply;
//!
//! let failed: Result<(), &str> = Err("no such warp");
//! let shown = failed.into_reply().map(|t| t.plain_text());
//! assert_eq!(shown.as_deref(), Some("no such warp"));
//! ```
//!
//! | In the pattern | Parameter type | The player types |
//! |---|---|---|
//! | `<x:word>`, `<x:a\|b>` | `&str`, `String` | one word |
//! | `<x:text>` (last) | `&str`, `String` | the rest of the line |
//! | `<x:int>`, `<x:int(1..5)>` | `i32`, `i64` | a whole number |
//! | `<x:bool>` | `bool` | `true` or `false` |
//! | `<x:player>` | [`PlayerHandle`] | a name, `@s` or `@p` |
//! | `<x:players>` | `&[PlayerHandle]`, `Vec<PlayerHandle>` | a name, `@s`, `@p` or `@a` |
//! | `<x:position>` | `[f64; 3]` | three numbers, `~` for where the player is |
//! | `<x:decimal>`, `<x:decimal(0.5..2)>` | `f64` | a number |
//! | `<x:duration>` | [`Duration`] | `90` (ticks), `4.5s` or `2d` |
//! | `<x:item>`, `<x:block>` | `&str`, `String` | an item ID, or a block state such as `oak_stairs[facing=east]` |
//! | `<x:world>` | `&str`, `String` | a world ID |
//! | `<x:entity>`, `<x:entities>` | [`Entity`], `&[Entity]`, `Vec<Entity>` | a name, a UUID or a selector |
//! | `<x:offline_player>` | [`Profile`] | the name of a player, online or not |
//! | `[x:kind]` (last) | `Option` of the type above | nothing, or what the kind takes |
//!
//! To complete an argument with words that the plugin knows only when asked, such as the
//! names of the warps, write a second method with `#[orewyn::suggests]` and the command's
//! pattern and argument. It returns the words; the instance shows the player those that
//! start with what is typed. Needs `host:display/write`.
//!
//! ```text
//! #[orewyn::suggests("warp <place:word>", "place")]
//! fn places(&mut self, ctx: &mut Ctx, at: &PlayerCommandSuggest) -> Vec<String> { .. }
//! ```

use alloc::string::{String, ToString};
use core::fmt::Display;

mod args;

pub use args::{__arg, Arg, Duration, Entity, FromArg, Profile, kind};

#[cfg(orewyn_worlds)]
use crate::ctx::Ctx;
use crate::error::Error;
use crate::events::PlayerCommand;
use crate::handles::PlayerHandle;
use crate::text::Text;

/// Who ran a command and what they typed: the second parameter after `ctx` of
/// a `#[orewyn::command]` method.
#[derive(Debug, Clone, Copy)]
pub struct Command<'a> {
    /// The player who typed it; `None` for standard input and RCON.
    pub sender: Option<PlayerHandle>,
    /// The line without its `/`.
    pub line: &'a str,
    /// What the answer to standard input or RCON goes to.
    #[cfg_attr(
        not(orewyn_worlds),
        allow(dead_code, reason = "a world plugin reads it")
    )]
    console: Option<u32>,
    /// The sign whose click ran it. [`Command::reply`] then says nothing, as vanilla
    /// runs a sign's command in silence.
    pub sign: Option<[i32; 3]>,
}

impl<'a> Command<'a> {
    /// The player who typed it, for a command that declares `needs_player`:
    /// the instance refuses such a command from standard input and RCON.
    ///
    /// # Errors
    ///
    /// Standard input or RCON ran a command that does not declare it.
    pub fn player(&self) -> Result<PlayerHandle, Error> {
        self.sender
            .ok_or_else(|| Error::new("this command needs a player"))
    }

    #[doc(hidden)]
    #[must_use]
    pub fn __of(event: &'a PlayerCommand) -> Self {
        Self {
            sender: event.player,
            line: &event.line,
            console: event.console,
            sign: event.sign,
        }
    }
}

#[cfg(orewyn_worlds)]
impl Command<'_> {
    /// Sends the sender a message. A method that returns its message does not
    /// need this; use it to say more than one thing. Needs
    /// `host:display/write`.
    pub fn reply(&self, ctx: &mut Ctx, message: impl Into<Text>) {
        if self.sign.is_some() {
            return;
        }
        let message = message.into();
        // The sender can have left between typing and now.
        let _ = match (self.sender, self.console) {
            (Some(player), _) => ctx.tell_styled(player, &message),
            (None, Some(console)) => ctx.answer_console(console, &message),
            (None, None) => Ok(()),
        };
    }
}

/// What a command method may return: the message for the sender, if any. An
/// `Err` is shown in red.
pub trait IntoReply {
    /// The message.
    fn into_reply(self) -> Option<Text>;
}

impl IntoReply for () {
    fn into_reply(self) -> Option<Text> {
        None
    }
}

impl IntoReply for Text {
    fn into_reply(self) -> Option<Text> {
        Some(self)
    }
}

impl IntoReply for String {
    fn into_reply(self) -> Option<Text> {
        Some(self.into())
    }
}

impl IntoReply for &str {
    fn into_reply(self) -> Option<Text> {
        Some(self.into())
    }
}

impl<T: IntoReply> IntoReply for Option<T> {
    fn into_reply(self) -> Option<Text> {
        self.and_then(IntoReply::into_reply)
    }
}

impl<T: IntoReply, E: Display> IntoReply for Result<T, E> {
    fn into_reply(self) -> Option<Text> {
        match self {
            Ok(ok) => ok.into_reply(),
            Err(e) => Some(Text::plain(e.to_string()).color("red")),
        }
    }
}
