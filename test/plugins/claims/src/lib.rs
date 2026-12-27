//! `/claim <mob> <at>` takes the point of interest at a block for a mob and tells the caller
//! what came of it. `/release <mob> <at>` gives it back, and `/slay <mob>` kills one.
#![no_std]

use orewyn::cmd::Entity;
use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Claims {
    /// The claims that wait for their answer and who asked.
    open: Vec<(Ticket, PlayerHandle)>,
}

#[orewyn::handlers]
impl Claims {
    #[orewyn::command("claim <mob:entity> <at:block_pos>")]
    fn claim(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        mob: Entity,
        at: BlockPos,
    ) -> Result<(), Error> {
        let player = cmd.player()?;
        let world = ctx.world_of(player)?;
        let ticket = ctx.claim_point(world, &mob.uuid, at)?;
        self.open.push((ticket, player));
        Ok(())
    }

    #[orewyn::command("release <mob:entity> <at:block_pos>")]
    fn release(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        mob: Entity,
        at: BlockPos,
    ) -> Result<(), Error> {
        let world = ctx.world_of(cmd.player()?)?;
        ctx.release_point(world, &mob.uuid, at)
    }

    #[orewyn::command("slay <mob:entity>")]
    fn slay(&mut self, ctx: &mut Ctx, _: &Command, mob: Entity) -> Result<(), Error> {
        ctx.kill_any(&mob.uuid)
    }

    #[orewyn::point_claimed]
    fn claimed(&mut self, ctx: &mut Ctx, reply: &Answer<bool>) {
        let Some(at) = self.open.iter().position(|(t, _)| *t == reply.ticket) else {
            return;
        };
        let (_, player) = self.open.remove(at);
        let said = match &reply.result {
            Ok(true) => "claimed",
            Ok(false) => "refused",
            Err(why) => why.message(),
        };
        if let Err(e) = ctx.tell(player, said) {
            ctx.warn(e.message());
        }
    }
}
