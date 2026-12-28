//! `/nbt-get`, `/nbt-merge`, `/nbt-set` and `/nbt-remove` on an entity or player, and the same
//! with `box` in the name on a command storage. A read is told to whoever asked, as
//! `<path>: <matches>`.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::cmd::Entity;
use orewyn::nbt_data::{DataTarget, Tag};
use orewyn::prelude::*;
use orewyn::cmd::Later;
use orewyn::{Answer, Ticket, Uuid};

#[orewyn::plugin]
#[derive(Default)]
struct Data {
    /// Who asked, and for which path.
    asked: Vec<(Ticket, Later, String)>,
}

impl Data {
    fn get(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        target: DataTarget<'_>,
        path: &str,
    ) -> Result<(), Error> {
        let ticket = ctx.fetch_data(target, path)?;
        self.asked.push((ticket, cmd.later(ctx), path.into()));
        Ok(())
    }
}

/// The UUID of the one entity that a selector named.
fn one(who: &[Entity]) -> Result<Uuid, Error> {
    let first = who.first().ok_or_else(|| Error::new("nobody"))?;
    Ok(first.uuid)
}

#[orewyn::handlers]
impl Data {
    #[orewyn::command("nbt-get <who:entities> <path:string>")]
    fn entity_get(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        who: &[Entity],
        path: &str,
    ) -> Result<(), Error> {
        self.get(ctx, cmd, DataTarget::Entity(one(who)?), path)
    }

    #[orewyn::command("nbt-merge <who:entities> <value:text>")]
    fn entity_merge(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[Entity],
        value: &str,
    ) -> Result<(), Error> {
        ctx.merge_data(DataTarget::Entity(one(who)?), "", value)
    }

    #[orewyn::command("nbt-set <who:entities> <path:string> <value:text>")]
    fn entity_set(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[Entity],
        path: &str,
        value: &str,
    ) -> Result<(), Error> {
        let value = ctx.parse_snbt(value)?;
        ctx.set_data(DataTarget::Entity(one(who)?), path, value)
    }

    #[orewyn::command("nbt-remove <who:entities> <path:string>")]
    fn entity_remove(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[Entity],
        path: &str,
    ) -> Result<(), Error> {
        ctx.remove_data(DataTarget::Entity(one(who)?), path)
    }

    #[orewyn::command("nbt-box-get <path:string>")]
    fn box_get(&mut self, ctx: &mut Ctx, cmd: &Command, path: &str) -> Result<(), Error> {
        self.get(ctx, cmd, DataTarget::Storage("test:box"), path)
    }

    /// Waits and never finishes.
    #[orewyn::command("nbt-forget")]
    fn forget(&mut self, ctx: &mut Ctx, cmd: &Command) {
        let _later = cmd.later(ctx);
        cmd.reply(ctx, "forgotten");
    }

    #[orewyn::command("nbt-box-merge <value:text>")]
    fn box_merge(&mut self, ctx: &mut Ctx, _cmd: &Command, value: &str) -> Result<(), Error> {
        ctx.merge_data(DataTarget::Storage("test:box"), "", value)
    }

    #[orewyn::command("nbt-box-remove <path:string>")]
    fn box_remove(&mut self, ctx: &mut Ctx, _cmd: &Command, path: &str) -> Result<(), Error> {
        ctx.remove_data(DataTarget::Storage("test:box"), path)
    }

    #[orewyn::data_read]
    fn read(&mut self, ctx: &mut Ctx, reply: &Answer<Vec<Tag>>) -> Result<(), Error> {
        let Some(at) = self.asked.iter().position(|(t, ..)| *t == reply.ticket) else {
            return Ok(());
        };
        let (_, later, path) = self.asked.remove(at);
        let said = match &reply.result {
            Ok(found) => format!("{path}: {found:?}"),
            Err(why) => format!("{path}: {why}"),
        };
        later.reply(ctx, said);
        later.done(ctx);
        Ok(())
    }
}
