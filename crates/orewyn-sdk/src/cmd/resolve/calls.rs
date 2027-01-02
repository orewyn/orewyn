//! The calls that ask for words to be resolved, and what an answer does.

use alloc::string::String;
use core::sync::atomic::{AtomicU32, Ordering};

use super::{Resolved, TICKET, Words};
use crate::answer::Ticket;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::events::CommandSource;

/// The number of the next call of this copy.
static NEXT: AtomicU32 = AtomicU32::new(1);

impl Ctx {
    /// Resolves words as a command of `source` would, after this call and before
    /// anything else goes on. `#[orewyn::resolved]` gets the values. A function runs
    /// then. A selector needs
    /// a level of 2, and the level is at most that. Needs `host:commands/run`. Over 128
    /// words, or words that match over 65,536 entities and players together, the
    /// answer is an error.
    ///
    /// # Errors
    ///
    /// The words are over 32 KiB or hold a line break, or the permission is missing.
    pub fn resolve(
        &mut self,
        source: &CommandSource,
        words: &[Words<'_>],
    ) -> Result<Ticket, Error> {
        self.resolve_for(source, words, 0)
    }

    #[allow(
        clippy::unused_self,
        reason = "a call to the host goes through the context"
    )]
    fn resolve_for(
        &mut self,
        source: &CommandSource,
        words: &[Words<'_>],
        console: u32,
    ) -> Result<Ticket, Error> {
        let mut lines = String::new();
        for word in words {
            let (kind, text) = match word {
                Words::Entity(t) => ("entity", t),
                Words::Entities(t) => ("entities", t),
                Words::Player(t) => ("player", t),
                Words::Players(t) => ("players", t),
                Words::Position(t) => ("position", t),
                Words::BlockPos(t) => ("block_pos", t),
                Words::Rotation(t) => ("rotation", t),
                Words::Function(t) => ("function", t),
            };
            if text.contains('\n') {
                return Err(Error::new("a word holds no line break"));
            }
            for part in [kind, " ", text, "\n"] {
                lines.push_str(part);
            }
        }
        let [sender, executor] = super::super::run::uuids(source);
        let tag = NEXT.fetch_add(1, Ordering::Relaxed);
        crate::world::host::commands::run::resolve(
            &lines,
            &sender,
            &executor,
            &source.world,
            &super::super::run::place(source),
            source.level,
            source.origin.0,
            console,
            tag,
        )?;
        Ok(Ticket(TICKET | u64::from(tag)))
    }
}

impl Resolved {
    /// Runs `line` as `source` says, as part of the command that asked: what it says
    /// goes where that command's does. `tag` is as of [`Ctx::run_command`].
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

    /// [`Ctx::resolve`] again, as part of the command that asked.
    ///
    /// # Errors
    ///
    /// As [`Ctx::resolve`].
    pub fn resolve(
        &self,
        ctx: &mut Ctx,
        source: &CommandSource,
        words: &[Words<'_>],
    ) -> Result<Ticket, Error> {
        ctx.resolve_for(source, words, self.console.unwrap_or(0))
    }

    /// [`Command::set_result`](super::super::Command::set_result) for the command that
    /// asked. Needs `host:display/write`.
    pub fn set_result(&self, ctx: &mut Ctx, value: i32) {
        if let Some(console) = self.console {
            // Fails only without the grant.
            let _ = ctx.command_result(console, value);
        }
    }
}

impl super::super::Command<'_> {
    /// [`Ctx::resolve`] as part of this command, so that [`Resolved::run`] answers
    /// where this command does.
    ///
    /// # Errors
    ///
    /// As [`Ctx::resolve`].
    pub fn resolve(
        &self,
        ctx: &mut Ctx,
        source: &CommandSource,
        words: &[Words<'_>],
    ) -> Result<Ticket, Error> {
        ctx.resolve_for(source, words, self.console.unwrap_or(0))
    }
}
