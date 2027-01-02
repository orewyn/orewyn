//! `/nbt-get`, `/nbt-merge`, `/nbt-set` and `/nbt-remove` on an entity or player, and the same
//! with `box` in the name on a command storage. A read is told to whoever asked, as
//! `<path>: <matches>`. `/nbt-away-get` and `/nbt-away-set` take the UUID of a player.
//!
//! `/tag-new` holds a compound, and the other `/tag-` commands use paths on it at once.
//! `/tag-deep` reads, writes, clones, compares and drops values of the full depth.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::cmd::Entity;
use orewyn::cmd::Later;
use orewyn::nbt;
use orewyn::nbt_data::{Compound, DataTarget, Edited, Tag, TagEdit};
use orewyn::prelude::*;
use orewyn::{Answer, Ticket, Uuid};

#[orewyn::plugin]
#[derive(Default)]
struct Data {
    /// Who asked, and for which path.
    asked: Vec<(Ticket, Later, String)>,
    /// The compound that the `/tag-` commands use.
    held: Compound,
}

impl Data {
    /// Changes the held compound and says what that did.
    fn edit(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        path: &str,
        edit: TagEdit<'_>,
    ) -> Result<(), Error> {
        let done = ctx.write_tag(&mut self.held, path, edit)?;
        let said = match done {
            Edited::Changed(count) => format!("changed {count}"),
            why => format!("{why:?}"),
        };
        cmd.reply(ctx, said);
        Ok(())
    }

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

/// Reads, writes, clones, compares and drops a value of 512 levels, all compounds or all
/// lists but the root, on the plugin's stack.
fn deep(list: bool) -> Result<bool, Error> {
    let mut value = Tag::Compound(Compound::new());
    for _ in 2..512 {
        value = if list {
            Tag::List(alloc::vec![value])
        } else {
            Tag::Compound(Compound::from([(String::new(), value)]))
        };
    }
    let root = Compound::from([(String::from("v"), value)]);
    let bytes = nbt::write_unnamed(&root);
    let read = nbt::read_unnamed(&bytes).map_err(|why| Error::new(format!("{why}")))?;
    let copy = read.clone();
    Ok(copy == root && nbt::write_unnamed(&copy) == bytes)
}

/// The saved data of the player whose UUID `text` is.
fn away(text: &str) -> Result<DataTarget<'static>, Error> {
    let uuid: Uuid = text.parse()?;
    Ok(DataTarget::Player(uuid))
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

    #[orewyn::command("nbt-away-get <player:string> <path:string>")]
    fn away_get(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        player: &str,
        path: &str,
    ) -> Result<(), Error> {
        self.get(ctx, cmd, away(player)?, path)
    }

    #[orewyn::command("nbt-away-set <player:string> <path:string> <value:text>")]
    fn away_set(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        player: &str,
        path: &str,
        value: &str,
    ) -> Result<(), Error> {
        let value = ctx.parse_snbt(value)?;
        ctx.set_data(away(player)?, path, value)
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

    #[orewyn::command("tag-deep")]
    fn tag_deep(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let said = format!("{} {}", deep(false)?, deep(true)?);
        cmd.reply(ctx, said);
        Ok(())
    }

    #[orewyn::command("tag-new <value:text>")]
    fn tag_new(&mut self, ctx: &mut Ctx, _cmd: &Command, value: &str) -> Result<(), Error> {
        let Tag::Compound(value) = ctx.parse_snbt(value)? else {
            return Err(Error::new("no compound"));
        };
        self.held = value;
        Ok(())
    }

    #[orewyn::command("tag-get <path:string>")]
    fn tag_get(&mut self, ctx: &mut Ctx, cmd: &Command, path: &str) -> Result<(), Error> {
        let found = ctx.select_tag(&self.held, path)?;
        cmd.reply(ctx, format!("{found:?}"));
        Ok(())
    }

    #[orewyn::command("tag-show")]
    fn tag_show(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let shown = ctx.show_tag(&Tag::Compound(self.held.clone()))?;
        cmd.reply(ctx, shown);
        Ok(())
    }

    #[orewyn::command("tag-merge <path:string> <value:text>")]
    fn tag_merge(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        path: &str,
        value: &str,
    ) -> Result<(), Error> {
        let value = ctx.parse_snbt(value)?;
        self.edit(ctx, cmd, path, TagEdit::Merge(&value))
    }

    #[orewyn::command("tag-set <path:string> <value:text>")]
    fn tag_set(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        path: &str,
        value: &str,
    ) -> Result<(), Error> {
        let value = ctx.parse_snbt(value)?;
        self.edit(ctx, cmd, path, TagEdit::Set(&value))
    }

    #[orewyn::command("tag-remove <path:string>")]
    fn tag_remove(&mut self, ctx: &mut Ctx, cmd: &Command, path: &str) -> Result<(), Error> {
        self.edit(ctx, cmd, path, TagEdit::Remove)
    }

    #[orewyn::command("tag-insert <path:string> <index:int> <value:text>")]
    fn tag_insert(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        path: &str,
        index: i64,
        value: &str,
    ) -> Result<(), Error> {
        let value = ctx.parse_snbt(value)?;
        let index = i32::try_from(index).map_err(|_| Error::new("no index"))?;
        self.edit(ctx, cmd, path, TagEdit::Insert(index, &value))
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
