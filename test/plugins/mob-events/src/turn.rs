//! A villager that a zombie kills: its death is cancelled, then its data is read, a zombie
//! villager is summoned with it and the villager is removed. The read waits for a tick, as a
//! decision handler cannot ask for one.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::nbt_data::{DataTarget, Tag};
use orewyn::prelude::*;
use orewyn::{Answer, Ticket};

use super::MobEvents;

/// A villager whose data is on its way.
pub(super) struct Turning {
    /// None until the read is asked for.
    ticket: Option<Ticket>,
    uuid: String,
    position: Vec3,
}

/// Whether this death turns the victim.
pub(super) fn turns(e: &EntityDeath) -> bool {
    e.entity.kind == "villager" && e.killer_mob.as_ref().is_some_and(|m| m.kind == "zombie")
}

impl MobEvents {
    pub(super) fn keep(&mut self, victim: &EventEntity) {
        self.turning.push(Turning {
            ticket: None,
            uuid: format!("{:032x}", victim.uuid),
            position: victim.position,
        });
    }

    pub(super) fn read(&mut self, ctx: &mut Ctx) -> Result<(), Error> {
        for turning in self.turning.iter_mut().filter(|t| t.ticket.is_none()) {
            let ticket = ctx.fetch_data(DataTarget::Entity(&turning.uuid), "")?;
            turning.ticket = Some(ticket);
        }
        Ok(())
    }

    pub(super) fn turn(&mut self, ctx: &mut Ctx, reply: &Answer<Vec<Tag>>) -> Result<(), Error> {
        let Some(at) = self
            .turning
            .iter()
            .position(|t| t.ticket == Some(reply.ticket))
        else {
            return Ok(());
        };
        let turning = self.turning.remove(at);
        let found = reply.result.as_ref().map_err(Clone::clone)?;
        let Some(Tag::Compound(data)) = found.first() else {
            return Err(Error::new("no data"));
        };
        let mut data = data.clone();
        // The new mob is another entity, with a whole health of its own.
        for key in ["UUID", "Pos", "Health"] {
            data.remove(key);
        }
        let world = ctx.world("orewyn:world")?;
        ctx.summon(world, "zombie_villager", turning.position, 0.0, Some(&data))?;
        ctx.remove_any(&turning.uuid)
    }
}
