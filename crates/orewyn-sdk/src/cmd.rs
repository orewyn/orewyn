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

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt::Display;

#[cfg(orewyn_worlds)]
use crate::ctx::Ctx;
use crate::error::Error;
use crate::events::PlayerCommand;
use crate::handles::PlayerHandle;
use crate::text::Text;

/// The value of one argument, as the instance sent it.
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    /// A word, a choice or the rest of the line.
    Text(String),
    /// A whole number.
    Int(i32),
    /// `true` or `false`.
    Bool(bool),
    /// The players meant, at least one.
    Players(Vec<PlayerHandle>),
    /// A point.
    Position([f64; 3]),
}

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
        }
    }
}

#[cfg(orewyn_worlds)]
impl Command<'_> {
    /// Sends the sender a message. A method that returns its message does not
    /// need this; use it to say more than one thing. Needs
    /// `host:display/write`.
    pub fn reply(&self, ctx: &mut Ctx, message: impl Into<Text>) {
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

/// What the pattern says an argument is. For the macro.
#[doc(hidden)]
pub mod kind {
    pub struct Str;
    pub struct Int;
    pub struct Bool;
    pub struct Player;
    pub struct Players;
    pub struct Position;
}

/// A parameter type that fits an argument of kind `K`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` does not fit this argument of the command pattern",
    note = "word, choice and text take `&str` or `String`; int takes `i32` or `i64`; bool takes `bool`; player takes `PlayerHandle`; players takes `&[PlayerHandle]` or `Vec<PlayerHandle>`; position takes `[f64; 3]`"
)]
pub trait FromArg<'a, K>: Sized {
    /// The value, if the argument is of the kind.
    fn from_arg(arg: &'a Arg) -> Option<Self>;
}

macro_rules! from_arg {
    ($kind:ident, $ty:ty, $pattern:pat => $value:expr) => {
        impl<'a> FromArg<'a, kind::$kind> for $ty {
            fn from_arg(arg: &'a Arg) -> Option<Self> {
                match arg {
                    $pattern => Some($value),
                    _ => None,
                }
            }
        }
    };
}

from_arg!(Str, &'a str, Arg::Text(t) => t);
from_arg!(Str, String, Arg::Text(t) => t.clone());
from_arg!(Int, i32, Arg::Int(i) => *i);
from_arg!(Int, i64, Arg::Int(i) => i64::from(*i));
from_arg!(Bool, bool, Arg::Bool(b) => *b);
from_arg!(Players, &'a [PlayerHandle], Arg::Players(p) => p);
from_arg!(Players, Vec<PlayerHandle>, Arg::Players(p) => p.clone());
from_arg!(Position, [f64; 3], Arg::Position(p) => *p);

impl<'a> FromArg<'a, kind::Player> for PlayerHandle {
    fn from_arg(arg: &'a Arg) -> Option<Self> {
        match arg {
            Arg::Players(p) => p.first().copied(),
            _ => None,
        }
    }
}

/// The argument at `at` as the type of the method's parameter. For the macro.
#[doc(hidden)]
pub fn __arg<'a, K, T: FromArg<'a, K>>(args: &'a [Arg], at: usize) -> Option<T> {
    args.get(at).and_then(T::from_arg)
}
