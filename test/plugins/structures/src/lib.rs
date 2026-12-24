//! `/find <world> <x> <z> <structures>` searches a world for each of the structures, split by
//! commas, and tells the player each answer as it arrives.
#![no_std]

use orewyn::prelude::*;
use orewyn::structures::{Located, Ticket};

#[orewyn::plugin]
#[derive(Default)]
struct Structures {
    /// The open searches: who asked and for what.
    open: Vec<(Ticket, PlayerHandle, String)>,
}

#[orewyn::handlers]
impl Structures {
    #[orewyn::command("find <world:word> <x:int> <z:int> <structures:text>")]
    fn find(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        world: &str,
        x: i32,
        z: i32,
        structures: &str,
    ) -> Result<(), Error> {
        let target = ctx.world(&format!("orewyn:{world}"))?;
        for name in structures.split(',') {
            let id = format!("minecraft:{name}");
            match ctx.locate_structure(target, &id, [x, 64, z], 100) {
                Ok(ticket) => {
                    let label = format!("{world} {name}");
                    self.open.push((ticket, cmd.player()?, label));
                }
                Err(e) => ctx.tell(cmd.player()?, &format!("{world} {name}: {e}"))?,
            }
        }
        Ok(())
    }

    #[orewyn::located]
    fn located(&mut self, ctx: &mut Ctx, reply: &Located) {
        let Some(at) = self.open.iter().position(|(t, ..)| *t == reply.ticket) else {
            return;
        };
        let (_, player, label) = self.open.remove(at);
        let answer = match &reply.result {
            Ok(Some([x, _, z])) => format!("{label}: {x} {z}"),
            Ok(None) => format!("{label}: -"),
            Err(e) => format!("{label}: {e}"),
        };
        if let Err(e) = ctx.tell(player, &answer) {
            ctx.warn(e.message());
        }
    }
}
