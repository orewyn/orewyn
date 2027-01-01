//! `/find <world>` counts the Nether portal blocks near the test frame, also in chunks that
//! are not loaded. `/point <world> <kind>` and `/biome <world> <biome>` tell the nearest of
//! each to that frame. `/into` puts the caller into that frame. A portal that leads nowhere is
//! told to its player, and a use of a crafting table says which hand did it. An item used on a
//! block says whether its player sneaks. `/watch` tells the
//! caller of each gateway without an exit that something is in, and `/open` gives those
//! gateways their exit.
#![no_std]

use orewyn::blocks::{BlockUse, ItemCost, Level, Nearest};
use orewyn::events::{GatewayTraveller, Hand, Reaction};
use orewyn::prelude::*;

/// Where the frame of the tests stands.
const FRAME: [i32; 3] = [1, 64, 3];
/// Where the gateways that `/open` gives an exit lead.
const EXIT: [i32; 3] = [20, 63, 20];

#[orewyn::plugin]
#[derive(Default)]
struct Portals {
    /// The open searches and who asked.
    open: Vec<(Ticket, PlayerHandle)>,
    /// Who hears of the gateways without an exit.
    watcher: Option<PlayerHandle>,
    /// The gateways that wait for one, with their world.
    gateways: Vec<(String, BlockPos)>,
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

    #[orewyn::command("point <world:word> <kind:word>")]
    fn point(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        world: &str,
        kind: &str,
    ) -> Result<(), Error> {
        let player = cmd.player()?;
        let world = ctx.world(world)?;
        self.ask(ctx, player, |ctx| ctx.locate_point(world, kind, FRAME))
    }

    #[orewyn::command("biome <world:word> <biome:word>")]
    fn biome(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        world: &str,
        biome: &str,
    ) -> Result<(), Error> {
        let player = cmd.player()?;
        let world = ctx.world(world)?;
        self.ask(ctx, player, |ctx| ctx.locate_biome(world, biome, FRAME))
    }

    #[orewyn::located_nearest]
    fn nearest(&mut self, ctx: &mut Ctx, reply: &Answer<Option<Nearest>>) {
        let said = match &reply.result {
            Ok(Some(Nearest { id, at })) => format!("{id} at {} {} {}", at.x, at.y, at.z),
            Ok(None) => "nothing near".into(),
            Err(why) => why.message().into(),
        };
        self.answer(ctx, reply.ticket, &said);
    }

    #[orewyn::command("into")]
    fn into_frame(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        let world = ctx.world_of(player)?;
        ctx.move_player_to(player, world, [2.0, 64.0, 3.5])
    }

    #[orewyn::command("watch")]
    fn watch(&mut self, _: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        self.watcher = Some(cmd.player()?);
        Ok(())
    }

    #[orewyn::command("open")]
    fn open_gateways(&mut self, ctx: &mut Ctx, _: &Command) -> Result<(), Error> {
        for (world, gateway) in self.gateways.drain(..) {
            let world = ctx.world(&world)?;
            ctx.set_gateway_exit(world, gateway, EXIT, true)?;
        }
        Ok(())
    }

    #[orewyn::react("orewyn:world/gateway")]
    fn gateway(&mut self, ctx: &mut Ctx, r: &Reaction<GatewayEntry>) {
        self.gateways.push((r.world.into(), r.event.gateway));
        let said = match &r.event.traveller {
            GatewayTraveller::Player(_) => "a player in a gateway".into(),
            GatewayTraveller::Entity(e) => format!("{} in a gateway", e.kind),
            GatewayTraveller::EnderPearl(_) => "a pearl in a gateway".into(),
        };
        if let Some(watcher) = self.watcher
            && let Err(e) = ctx.tell(watcher, &said)
        {
            ctx.warn(e.message());
        }
    }

    #[orewyn::points_found]
    fn found(&mut self, ctx: &mut Ctx, reply: &Answer<Vec<BlockPos>>) {
        let said = match &reply.result {
            Ok(points) => format!("found {}", points.len()),
            Err(why) => why.message().into(),
        };
        self.answer(ctx, reply.ticket, &said);
    }

    #[orewyn::react("orewyn:player/portal")]
    fn travelled(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerPortal>) {
        if r.event.to.is_empty()
            && let Err(e) = ctx.tell(r.event.player, "this portal leads nowhere")
        {
            ctx.warn(e.message());
        }
    }

    #[orewyn::react("orewyn:player/use-item-on-block")]
    fn item_used(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerUseItemOnBlock>) {
        let player = r.event.player;
        let sneaking = ctx.stance(player).unwrap_or_default().sneaking;
        let said = format!("item on {}, sneaking {sneaking}", r.event.block_id);
        if let Err(e) = ctx.tell(player, &said) {
            ctx.warn(e.message());
        }
    }

    #[orewyn::use_block]
    fn used(
        &mut self,
        ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        used: BlockUse,
        _item: &str,
    ) -> Option<ItemCost> {
        let said = match used.hand {
            Hand::Main => "used with the main hand",
            Hand::Off => "used with the off hand",
        };
        if let Err(e) = ctx.tell(used.player, said) {
            ctx.warn(e.message());
        }
        Some(ItemCost::Keep)
    }
}

impl Portals {
    /// Starts a search and keeps who asked, or tells them why it did not start.
    fn ask(
        &mut self,
        ctx: &mut Ctx,
        player: PlayerHandle,
        search: impl FnOnce(&mut Ctx) -> Result<Ticket, Error>,
    ) -> Result<(), Error> {
        match search(ctx) {
            Ok(ticket) => self.open.push((ticket, player)),
            Err(why) => ctx.tell(player, why.message())?,
        }
        Ok(())
    }

    /// Tells whoever asked for the search of `ticket`.
    fn answer(&mut self, ctx: &mut Ctx, ticket: Ticket, said: &str) {
        let Some(at) = self.open.iter().position(|(t, _)| *t == ticket) else {
            return;
        };
        let (_, player) = self.open.remove(at);
        if let Err(e) = ctx.tell(player, said) {
            ctx.warn(e.message());
        }
    }
}
