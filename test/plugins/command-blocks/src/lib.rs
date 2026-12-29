//! Runs the command that a player sets on a command block or a command block minecart, once,
//! and keeps its output and success count, as a plugin of command blocks would.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use orewyn::blocks::BlockEntity;
use orewyn::cmd::Ran;
use orewyn::events::{
    CommandBlockMode, CommandHeard, CommandHolder, CommandSource, PlayerSetCommand,
};
use orewyn::nbt;
use orewyn::nbt_data::{Compound, DataTarget, Tag};
use orewyn::prelude::*;
use orewyn::{Answer, Ticket};

/// A command that runs, or that waits for where its cart is.
struct Run {
    tag: u32,
    asked: PlayerSetCommand,
}

#[orewyn::plugin]
#[derive(Default)]
struct CommandBlocks {
    next: u32,
    running: Vec<Run>,
    carts: Vec<(Ticket, Run)>,
}

/// The block entity of a command block with what was set, and with what its command gave.
fn block_entity(asked: &PlayerSetCommand, automatic: bool, ran: Option<&Ran>) -> Vec<u8> {
    let mut data = settings(asked, ran);
    data.insert("id".into(), Tag::String("minecraft:command_block".into()));
    data.insert("auto".into(), Tag::Byte(automatic.into()));
    nbt::write_unnamed(&data)
}

/// What a block and a cart keep alike.
fn settings(asked: &PlayerSetCommand, ran: Option<&Ran>) -> Compound {
    let mut data = Compound::new();
    data.insert("Command".into(), Tag::String(asked.command.clone()));
    data.insert("TrackOutput".into(), Tag::Byte(asked.track_output.into()));
    if let Some(ran) = ran {
        data.insert("SuccessCount".into(), Tag::Int(ran.result));
        if asked.track_output {
            data.insert("LastOutput".into(), Tag::String(ran.output.clone()));
        }
    }
    data
}

/// What the player is told that the screen sent.
fn said(asked: &PlayerSetCommand) -> String {
    let holder = match asked.holder {
        CommandHolder::Block {
            mode,
            conditional,
            always_active,
            ..
        } => format!("{mode:?} conditional={conditional} always={always_active}"),
        CommandHolder::Cart(_) => "cart".to_string(),
    };
    let (command, track) = (&asked.command, asked.track_output);
    format!("set {holder} track={track}: {command}")
}

#[orewyn::handlers]
impl CommandBlocks {
    fn run(&mut self, ctx: &mut Ctx, run: Run, position: Vec3) -> Result<(), Error> {
        let source = CommandSource {
            position,
            heard: CommandHeard::All,
            ..CommandSource::server(&run.asked.world)
        };
        ctx.run_command(&source, &run.asked.command, run.tag)?;
        self.running.push(run);
        Ok(())
    }

    fn set_block(
        &mut self,
        ctx: &mut Ctx,
        asked: &PlayerSetCommand,
        ran: Option<&Ran>,
    ) -> Result<(), Error> {
        let CommandHolder::Block {
            pos,
            mode,
            conditional,
            always_active,
        } = asked.holder
        else {
            return Ok(());
        };
        let world = ctx.world(&asked.world)?;
        if ran.is_none() {
            let name = match mode {
                CommandBlockMode::Chain => "chain_command_block",
                CommandBlockMode::Repeating => "repeating_command_block",
                CommandBlockMode::Impulse => "command_block",
            };
            let state = format!("minecraft:{name}[conditional={conditional},facing=north]");
            let state = ctx.block_state(&state)?;
            ctx.set_blocks(world, &[(pos, state)], false)?;
        }
        let entity = BlockEntity {
            at: pos,
            nbt: block_entity(asked, always_active, ran),
        };
        ctx.set_block_entities(world, &[entity])
    }

    #[orewyn::react("orewyn:player/set-command")]
    fn set(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerSetCommand>) -> Result<(), Error> {
        let asked = r.event.clone();
        ctx.tell(asked.player, &said(&asked))?;
        self.next += 1;
        let tag = self.next;
        match asked.holder {
            CommandHolder::Block { pos, .. } => {
                self.set_block(ctx, &asked, None)?;
                let at = [pos.x, pos.y, pos.z].map(f64::from);
                self.run(ctx, Run { tag, asked }, at.into())
            }
            CommandHolder::Cart(uuid) => {
                let data = Tag::Compound(settings(&asked, None));
                ctx.merge_data_tag(DataTarget::Entity(uuid), "", data)?;
                let ticket = ctx.fetch_data(DataTarget::Entity(uuid), "Pos")?;
                self.carts.push((ticket, Run { tag, asked }));
                Ok(())
            }
        }
    }

    #[orewyn::data_read]
    fn place(&mut self, ctx: &mut Ctx, reply: &Answer<Vec<Tag>>) -> Result<(), Error> {
        let Some(at) = self.carts.iter().position(|(t, _)| *t == reply.ticket) else {
            return Ok(());
        };
        let (_, run) = self.carts.remove(at);
        let found = reply.result.as_ref().map_err(Clone::clone)?;
        let Some(Tag::List(pos)) = found.first() else {
            return Err(Error::new("a cart has a position"));
        };
        let &[Tag::Double(x), Tag::Double(y), Tag::Double(z)] = pos.as_slice() else {
            return Err(Error::new("a position is three numbers"));
        };
        self.run(ctx, run, [x, y, z].into())
    }

    #[orewyn::command_ran]
    fn ran(&mut self, ctx: &mut Ctx, ran: &Ran) -> Result<(), Error> {
        let Some(at) = self.running.iter().position(|r| r.tag == ran.tag) else {
            return Ok(());
        };
        let asked = self.running.remove(at).asked;
        let told = format!("ran {}: {}", ran.result, ran.output);
        ctx.tell(asked.player, &told)?;
        match asked.holder {
            CommandHolder::Block { .. } => self.set_block(ctx, &asked, Some(ran)),
            CommandHolder::Cart(uuid) => {
                let data = Tag::Compound(settings(&asked, Some(ran)));
                ctx.merge_data_tag(DataTarget::Entity(uuid), "", data)
            }
        }
    }
}
