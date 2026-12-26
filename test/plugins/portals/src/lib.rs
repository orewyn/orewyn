//! `/find <world>` counts the Nether portal blocks near the test frame, also in chunks that
//! are not loaded. `/into` puts the caller into that frame. A portal that leads nowhere is
//! told to its player, and a use of a crafting table says which hand did it.
#![no_std]

use orewyn::blocks::{Level, Points};
use orewyn::db::Ticket;
use orewyn::events::{Hand, Reaction};
use orewyn::prelude::*;

/// Where the frame of the tests stands.
const FRAME: [i32; 3] = [1, 64, 3];

#[orewyn::plugin]
#[derive(Default)]
struct Portals {
    /// The open searches and who asked.
    open: Vec<(Ticket, PlayerHandle)>,
}

#[orewyn::handlers]
impl Portals {
    #[orewyn::command("find <world:text>")]
    fn find(&mut self, ctx: &mut Ctx, cmd: &Command, world: &str) -> Result<(), Error> {
        let world = ctx.world(world)?;
        let ticket = ctx.find_points(world, FRAME, 16, "minecraft:nether_portal")?;
        self.open.push((ticket, cmd.player()?));
        Ok(())
    }

    #[orewyn::command("into")]
    fn into_frame(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        let world = ctx.world_of(player)?;
        ctx.move_player_to(player, world, [2.0, 64.0, 3.5])
    }

    #[orewyn::points_found]
    fn found(&mut self, ctx: &mut Ctx, reply: &Points) {
        let Some(at) = self.open.iter().position(|(t, _)| *t == reply.ticket) else {
            return;
        };
        let (_, player) = self.open.remove(at);
        let said = match &reply.result {
            Ok(points) => format!("found {}", points.len()),
            Err(why) => why.message().into(),
        };
        if let Err(e) = ctx.tell(player, &said) {
            ctx.warn(e.message());
        }
    }

    #[orewyn::react("orewyn:player/portal")]
    fn travelled(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerPortal>) {
        if r.event.to.is_empty()
            && let Err(e) = ctx.tell(r.event.player, "this portal leads nowhere")
        {
            ctx.warn(e.message());
        }
    }

    #[orewyn::use_block]
    fn used(
        &mut self,
        ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        player: PlayerHandle,
        _face: u8,
        hand: Hand,
        _item: &str,
    ) -> bool {
        let said = match hand {
            Hand::Main => "used with the main hand",
            Hand::Off => "used with the off hand",
        };
        if let Err(e) = ctx.tell(player, said) {
            ctx.warn(e.message());
        }
        true
    }
}
