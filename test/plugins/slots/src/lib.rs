//! `/slots` tells the slots of an entity that hold something, and `/slot` sets one, as
//! `/item` names them. The `-placed` commands take the first entity of a kind near the spawn,
//! which no selector names.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::cmd::Entity;
use orewyn::inventory::ItemSlots;
use orewyn::prelude::*;
use orewyn::{Answer, Ticket, Uuid};

#[orewyn::plugin]
#[derive(Default)]
struct Slots {
    /// Who asked.
    asked: Vec<(Ticket, PlayerHandle)>,
}

fn selected(who: &[Entity]) -> Result<Uuid, Error> {
    let first = who.first().ok_or_else(|| Error::new("nobody"))?;
    first.uuid.parse()
}

fn placed(ctx: &mut Ctx, kind: &str) -> Result<Uuid, Error> {
    let world = ctx.world("orewyn:world")?;
    let near = ctx.placed_entities(world, [0.5, 64.0, 0.5], 16.0)?;
    let found = near.into_iter().find(|p| p.kind == kind);
    Ok(Uuid(found.ok_or_else(|| Error::new("none placed"))?.uuid))
}

fn set(ctx: &mut Ctx, uuid: Uuid, slot: &str, item: &str) -> Result<(), Error> {
    let item = (item != "air").then(|| Item::new(item));
    ctx.set_item_slot(uuid, slot, item.as_ref())
}

impl Slots {
    fn ask(&mut self, ctx: &mut Ctx, cmd: &Command, uuid: Uuid) -> Result<(), Error> {
        let ticket = ctx.fetch_item_slots(uuid)?;
        self.asked.push((ticket, cmd.player()?));
        Ok(())
    }
}

#[orewyn::handlers]
impl Slots {
    #[orewyn::command("slots <who:entities>")]
    fn read(&mut self, ctx: &mut Ctx, cmd: &Command, who: &[Entity]) -> Result<(), Error> {
        self.ask(ctx, cmd, selected(who)?)
    }

    #[orewyn::command("slots-placed <kind:word>")]
    fn read_placed(&mut self, ctx: &mut Ctx, cmd: &Command, kind: &str) -> Result<(), Error> {
        let uuid = placed(ctx, kind)?;
        self.ask(ctx, cmd, uuid)
    }

    #[orewyn::command("slot <who:entities> <slot:word> <item:word>")]
    fn write(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[Entity],
        slot: &str,
        item: &str,
    ) -> Result<(), Error> {
        set(ctx, selected(who)?, slot, item)
    }

    #[orewyn::command("slot-placed <kind:word> <slot:word> <item:word>")]
    fn write_placed(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        kind: &str,
        slot: &str,
        item: &str,
    ) -> Result<(), Error> {
        let uuid = placed(ctx, kind)?;
        set(ctx, uuid, slot, item)
    }

    /// A loose item and a chest minecart, which `/summon` does not make.
    #[orewyn::command("slots-spawn")]
    fn spawn(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        let dirt = Item::new("dirt");
        ctx.spawn_item(world, [6.5, 63.0, 0.5], [0.0, 0.0, 0.0], &dirt, 32767)?;
        ctx.spawn_minecart(world, "chest_minecart", [0.5, 63.0, 4.5])
    }

    #[orewyn::item_slots_read]
    fn told(&mut self, ctx: &mut Ctx, reply: &Answer<ItemSlots>) -> Result<(), Error> {
        let Some(at) = self.asked.iter().position(|a| a.0 == reply.ticket) else {
            return Ok(());
        };
        let (_, player) = self.asked.remove(at);
        let text = match &reply.result {
            Ok(slots) => {
                let all: Vec<_> = slots.iter().collect();
                let held: Vec<String> = all
                    .iter()
                    .filter_map(|(name, item)| Some(format!("{name}={}", (*item)?.id())))
                    .collect();
                format!("{} slots: {}", all.len(), held.join(" "))
            }
            Err(e) => String::from(e.message()),
        };
        ctx.tell(player, &text)
    }
}
