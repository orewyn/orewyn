//! The commands that a sender can run, for a plugin that shows them, such as one that
//! provides `help`.

use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::nbt;
use orewyn_shared::world::tag::{Compound, Tag};

use super::resolve::string;
use crate::answer::Answer;
use crate::error::Error;

/// Who the host says sent the answer.
pub(crate) const SENDER: &str = "host:commands/list";

/// The bit that tells the tickets of [`Ctx::fetch_commands`](crate::Ctx) from the numbers of
/// the host and of [`Ctx::resolve`](crate::Ctx).
const TICKET: u64 = 1 << 62;

/// One command that a source can run.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CommandInfo {
    /// The name, without `/`.
    pub name: String,
    /// Its other names.
    pub aliases: Vec<String>,
    /// One line about it.
    pub description: String,
    /// The ways to write it that the source can use: the words after the name, such as
    /// `<player> [reason]`. An empty way is the name alone.
    pub ways: Vec<String>,
}

/// The answer of [`Ctx::fetch_commands`](crate::Ctx), for `#[orewyn::fetched_commands]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// The ticket that the call returned, and the commands, by name.
    pub answer: Answer<Vec<CommandInfo>>,
    /// The waiting command that asked. `ctx.answer_console` answers it.
    pub console: Option<u32>,
}

fn strings(c: &Compound, key: &str) -> Option<Vec<String>> {
    let Some(Tag::List(all)) = c.get(key) else {
        return None;
    };
    let all = all.iter().map(|v| match v {
        Tag::String(v) => Some(v.clone()),
        _ => None,
    });
    all.collect()
}

fn command(value: &Tag) -> Option<CommandInfo> {
    let Tag::Compound(c) = value else { return None };
    Some(CommandInfo {
        name: string(c, "name")?,
        aliases: strings(c, "aliases")?,
        description: string(c, "description")?,
        ways: strings(c, "ways")?,
    })
}

impl Listed {
    /// Reads the bytes of the host's message.
    pub(crate) fn read(payload: &[u8]) -> Option<Self> {
        let c = nbt::read_unnamed(payload).ok()?;
        let number = |key| match c.get(key) {
            Some(Tag::Int(v)) => Some(v.cast_unsigned()),
            _ => None,
        };
        let result = match c.get("commands") {
            Some(Tag::List(all)) => Ok(all.iter().map(command).collect::<Option<_>>()?),
            _ => Err(Error::from(string(&c, "error")?)),
        };
        Some(Self {
            answer: Answer::new(TICKET | u64::from(number("tag")?), result),
            console: number("console").filter(|c| *c != 0),
        })
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use core::sync::atomic::{AtomicU32, Ordering};

    use super::TICKET;
    use crate::answer::Ticket;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::events::CommandSource;

    /// The number of the next call of this copy.
    static NEXT: AtomicU32 = AtomicU32::new(1);

    impl Ctx {
        /// Lists the commands that `source` can run, those of every plugin among them, after
        /// this call. `#[orewyn::fetched_commands]` gets them. Without a player, the ways that
        /// need one are left out. The level is at most that of [`Ctx::run_command`]. Needs
        /// `host:commands/run`. A plugin gets at most 64 lists in a tick.
        ///
        /// # Errors
        ///
        /// The permission is missing.
        pub fn fetch_commands(&mut self, source: &CommandSource) -> Result<Ticket, Error> {
            fetch(source, 0)
        }
    }

    fn fetch(source: &CommandSource, console: u32) -> Result<Ticket, Error> {
        let [sender, _] = super::super::run::uuids(source);
        let tag = NEXT.fetch_add(1, Ordering::Relaxed);
        crate::world::host::commands::run::list(
            &sender,
            source.level,
            source.origin.0,
            console,
            tag,
        )?;
        Ok(Ticket(TICKET | u64::from(tag)))
    }

    impl super::super::Command<'_> {
        /// [`Ctx::fetch_commands`] as part of this command, so that the console and RCON get
        /// the list of their own level. Keep the command open with [`Command::later`] to
        /// answer it.
        ///
        /// # Errors
        ///
        /// As [`Ctx::fetch_commands`].
        ///
        /// [`Command::later`]: super::super::Command::later
        pub fn fetch_commands(
            &self,
            ctx: &mut Ctx,
            source: &CommandSource,
        ) -> Result<Ticket, Error> {
            let _ = ctx;
            fetch(source, self.console.unwrap_or(0))
        }
    }
}
