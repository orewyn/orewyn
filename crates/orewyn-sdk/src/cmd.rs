//! Commands: write a method, get a command.
//!
//! `#[orewyn::command]` in a `#[orewyn::handlers]` block turns a method into a
//! command. The instance does the rest. It checks what the player typed and
//! completes it in the client. It shows the command in `/help` only to players
//! who are allowed to run it. It calls the method with typed arguments and sends
//! what the method returns back to the player.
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
//! A pattern is the name of the command, then words and arguments. The name of the command
//! and of each argument is lower case. Words and choices can have capitals, as in
//! `team modify <team:word> friendlyFire <allowed:bool>` or `<value:never|hideForOwnTeam>`.
//! The player types them as written. A word can also be `*` alone, as in `random reset *`.
//!
//! | In the pattern | Parameter type | The player types |
//! |---|---|---|
//! | `<x:word>`, `<x:a\|b>` | `&str`, `String` | one word |
//! | `<x:text>` (last) | `&str`, `String` | the rest of the line |
//! | `<x:int>`, `<x:int(1..5)>` | `i32`, `i64` | a whole number |
//! | `<x:bool>` | `bool` | `true` or `false` |
//! | `<x:player>` | [`PlayerHandle`] | a name, `@s` or `@p` |
//! | `<x:players>` | `&[PlayerHandle]`, `Vec<PlayerHandle>` | a name, `@s`, `@p` or `@a` |
//! | `<x:position>` | [`Vec3`] | three numbers, `~` for where the player is |
//! | `<x:decimal>`, `<x:decimal(0.5..2)>` | `f64` | a number |
//! | `<x:duration>` | [`Duration`] | `90` (ticks), `4.5s` or `2d` |
//! | `<x:item>`, `<x:block>` | `&str`, `String` | an item ID with any components, or a block state such as `oak_stairs[facing=east]` |
//! | `<x:world>` | `&str`, `String` | a world ID |
//! | `<x:entity>`, `<x:entities>` | [`Entity`], `&[Entity]`, `Vec<Entity>` | a name, a UUID or a selector |
//! | `<x:offline_player>` | [`Profile`] | the name of a player, online or not |
//! | `<x:score_holder>` | `&str`, `String` | any name, a UUID or a selector of one entity |
//! | `<x:score_holders>` | `&[String]`, `Vec<String>` | any name, a UUID, `*` or a selector |
//! | `<x:block_pos>` | [`BlockPos`] | three whole numbers or `~` |
//! | `<x:column_pos>`, `<x:vec2>` | `[i32; 2]`, `[f64; 2]` | `x z` |
//! | `<x:rotation>`, `<x:angle>` | [`Rotation`], `f64` | yaw and pitch, or a yaw, `~` for the source's |
//! | `<x:int_range>`, `<x:float_range>` | [`Range`] | `5`, `1..5`, `..5` or `3..` |
//! | `<x:message>` (last) | `&str`, `String` | the rest of the line, with selectors as names |
//! | `<x:id>`, `<x:resource(mob_effect)>`, `<x:resource_or_tag(item)>` | `&str`, `String` | a namespaced ID. The client completes a registry |
//! | `<x:string>`, `<x:uuid>`, `<x:swizzle>` | `&str`, `String` | a word or quoted text, a UUID, axes |
//! | `<x:component>`, `<x:nbt>`, `<x:nbt_tag>`, `<x:nbt_path>` | `&str`, `String` | SNBT or a path into it. [`crate::values`] turns SNBT into values |
//! | `<x:block_predicate>`, `<x:item_predicate>`, `<x:structure>`, `<x:biome>`, `<x:poi>`, `<x:slot>`, `<x:slots>`, `<x:particle>` | `&str`, `String` | as vanilla writes them |
//! | `[x:kind]` (last) | `Option` of the type above | nothing, or what the kind takes |
//!
//! To complete an argument with words that the plugin knows only when asked, such as the
//! names of the warps, write a second method. Give it `#[orewyn::suggests]` and the command's
//! pattern and argument. It returns the words. The instance shows the player those that
//! start with what is typed. Needs `host:display/write`.
//!
//! ```text
//! #[orewyn::suggests("warp <place:word>", "place")]
//! fn places(&mut self, ctx: &mut Ctx, at: &PlayerCommandSuggest) -> Vec<String> { .. }
//! ```

mod args;
mod reply;
#[cfg(orewyn_worlds)]
mod report;
pub(crate) mod resolve;
pub(crate) mod run;

pub use args::{__arg, Arg, Duration, Entity, FromArg, Profile, Range, kind};
pub use reply::IntoReply;
pub use resolve::{Resolved, Words};
pub use run::Ran;

#[cfg(orewyn_worlds)]
mod later;
#[cfg(orewyn_worlds)]
pub use later::Later;

#[cfg(orewyn_worlds)]
use crate::ctx::Ctx;
use crate::error::Error;
#[cfg(orewyn_worlds)]
use crate::events::CommandHeard;
use crate::events::{CommandSource, PlayerCommand};
use crate::handles::PlayerHandle;
use crate::{BlockPos, Rotation, Vec3};

/// Who ran a command and what they typed: the second parameter after `ctx` of
/// a `#[orewyn::command]` method.
#[derive(Debug, Clone, Copy)]
pub struct Command<'a> {
    /// The player who sent the line. It is `None` for standard input, RCON and functions that
    /// run by themselves.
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
    pub sign: Option<BlockPos>,
    /// Who runs it, as whom and where. It is `None` for a command that has no call.
    source: Option<&'a CommandSource>,
    /// What [`Command::message`] gives.
    message: Option<crate::uuid::Uuid>,
}

impl<'a> Command<'a> {
    /// Who runs it, as whom and where: a plugin that runs another command clones it and
    /// changes what differs, as `execute` does.
    #[must_use]
    pub fn source(&self) -> Option<&'a CommandSource> {
        self.source
    }

    /// The ID of the `<x:message>` argument of a typed line, which
    /// `Ctx::send_player_message` takes to send it on with the player's signature.
    #[must_use]
    pub fn message(&self) -> Option<crate::uuid::Uuid> {
        self.message
    }

    /// The player who runs it, for a command that declares `needs_player`: the player
    /// that `@s` means, which `execute as` changes. The instance refuses such a command
    /// when that is no player.
    ///
    /// # Errors
    ///
    /// The executor is no player, and the command does not declare `needs_player`.
    pub fn player(&self) -> Result<PlayerHandle, Error> {
        match self.source {
            Some(source) => source.executor.as_ref().and_then(|e| e.player),
            None => self.sender,
        }
        .ok_or_else(|| Error::new("this command needs a player"))
    }

    /// Who runs it: the entity or player that `@s` means. It is `None` for standard input,
    /// RCON and functions that run by themselves.
    #[must_use]
    pub fn executor(&self) -> Option<&'a Entity> {
        self.source.and_then(|s| s.executor.as_ref())
    }

    /// The ID of the world it runs in.
    #[must_use]
    pub fn world(&self) -> &'a str {
        self.source.map_or("", |s| &s.world)
    }

    /// The point that `~` counts from, at the feet.
    #[must_use]
    pub fn position(&self) -> Vec3 {
        self.source.map(|s| s.position).unwrap_or_default()
    }

    /// Where the source looks.
    #[must_use]
    pub fn rotation(&self) -> Rotation {
        self.source.map(|s| s.rotation).unwrap_or_default()
    }

    /// The operator level of the source, 0 to 4.
    #[must_use]
    pub fn level(&self) -> u8 {
        self.source.map_or(0, |s| s.level)
    }

    #[cfg(orewyn_worlds)]
    fn heard(&self) -> CommandHeard {
        self.source.map_or(CommandHeard::All, |s| s.heard)
    }

    #[doc(hidden)]
    #[must_use]
    pub fn __of(event: &'a PlayerCommand) -> Self {
        Self {
            sender: event.player,
            line: &event.line,
            console: event.console,
            sign: event.sign,
            source: event.call.as_ref().map(|c| &c.source),
            message: event.call.as_ref().and_then(|c| c.message),
        }
    }
}

#[cfg(orewyn_worlds)]
impl Command<'_> {
    /// Runs `line` as part of this command: what it says goes where this command's does.
    /// Its result reaches `#[orewyn::command_ran]` when `tag` is not 0. Needs
    /// `host:commands/run`.
    ///
    /// # Errors
    ///
    /// As [`Ctx::run_command`].
    pub fn run(
        &self,
        ctx: &mut Ctx,
        source: &CommandSource,
        line: &str,
        tag: u32,
    ) -> Result<(), Error> {
        ctx.run_line(source, line, self.console.unwrap_or(0), tag)
    }

    /// Runs a function or a function tag as part of this command, as the built-in
    /// `function` does ([`Ctx::run_function`]). A command that waits for a result, and has
    /// none, gets what the function returns, or 0.
    ///
    /// # Errors
    ///
    /// As [`Ctx::run_command`].
    pub fn run_function(
        &self,
        ctx: &mut Ctx,
        source: &CommandSource,
        function: &str,
        arguments: &str,
        tag: u32,
    ) -> Result<(), Error> {
        let console = self.console.unwrap_or(0);
        ctx.run_function_for(source, function, arguments, console, tag)
    }

    /// Runs `line` and ends the function that runs this command, with the result of the
    /// line, as `return run <line>` does. Outside a function it runs the line.
    ///
    /// # Errors
    ///
    /// As [`Ctx::run_command`].
    pub fn return_run(
        &self,
        ctx: &mut Ctx,
        source: &CommandSource,
        line: &str,
    ) -> Result<(), Error> {
        ctx.return_line(source, line, self.console.unwrap_or(0))
    }

    /// Sends what a command method returned, and tells the instance of a failure.
    #[doc(hidden)]
    pub fn __answer(&self, ctx: &mut Ctx, out: impl IntoReply) {
        let failed = out.failed();
        if failed {
            self.set_result(ctx, 0);
        }
        if let Some(message) = out.into_reply()
            && (!failed || self.heard() == CommandHeard::All)
        {
            self.reply(ctx, message);
        }
    }
}
