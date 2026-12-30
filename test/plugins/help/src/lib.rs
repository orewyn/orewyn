//! `help` and `stop` as a plugin provides them, in place of the built-in ones, and the
//! commands of a second plugin, which `help` lists too.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::cmd::{Later, Listed};
use orewyn::prelude::*;

/// `/help <name>`: one line for each way of the command, with its aliases and description.
#[orewyn::plugin(id = "test:help")]
#[derive(Default)]
struct Help {
    /// Who waits for which list, and the name that they asked about.
    waiting: Vec<(Ticket, Later, String)>,
}

#[orewyn::handlers(id = "test:help")]
impl Help {
    #[orewyn::command("help <command:word>")]
    fn help(&mut self, ctx: &mut Ctx, cmd: &Command, command: &str) -> Result<(), Error> {
        let source = cmd.source().ok_or_else(|| Error::new("no source"))?;
        let ticket = cmd.fetch_commands(ctx, source)?;
        self.waiting.push((ticket, cmd.later(ctx), command.into()));
        Ok(())
    }

    #[orewyn::fetched_commands]
    fn listed(&mut self, ctx: &mut Ctx, listed: &Listed) -> Result<(), Error> {
        let ticket = listed.answer.ticket;
        let Some(at) = self.waiting.iter().position(|w| w.0 == ticket) else {
            return Ok(());
        };
        let (_, later, name) = self.waiting.swap_remove(at);
        let all = listed.answer.result.clone()?;
        match all.into_iter().find(|c| c.name == name) {
            Some(c) => {
                for way in &c.ways {
                    let aliases = c.aliases.join(",");
                    let line = format!("/{name} {way} [{aliases}] {}", c.description);
                    later.reply(ctx, line);
                }
            }
            None => later.reply(ctx, "no such command"),
        }
        later.done(ctx);
        Ok(())
    }

    /// Stops nothing
    #[orewyn::command("stop")]
    fn stop(&mut self, _: &mut Ctx, _: &Command) -> &'static str {
        "not stopping"
    }
}

#[orewyn::plugin(id = "test:help/vault")]
#[derive(Default)]
struct Vault;

#[orewyn::handlers(id = "test:help/vault")]
impl Vault {
    /// Opens the vault
    #[orewyn::command("vault open", permission = "test:vault")]
    fn open(&mut self, _: &mut Ctx, _: &Command) -> &'static str {
        "open"
    }

    /// Looks at the vault
    #[orewyn::command("peek", needs_player)]
    fn peek(&mut self, _: &mut Ctx, _: &Command) -> &'static str {
        "peek"
    }
}

orewyn::export!(Help, Vault);
