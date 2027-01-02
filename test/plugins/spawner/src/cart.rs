//! What the test does with a spawner minecart: places one, writes its spawner data and runs
//! its spawner once, in a visit of the block that the cart is in.

use alloc::format;
use alloc::string::ToString;

use orewyn::blocks::Level;
use orewyn::chunks::tag::Compound;
use orewyn::nbt_data::{DataTarget, Tag};
use orewyn::prelude::*;
use orewyn::{Answer, Ticket, Uuid};

/// Where the cart stands, on a rail of the test.
const CART: [f64; 3] = [2.5, 63.0, 2.5];

/// What the answer to a read is for.
enum Then {
    /// Say that the cart has its data.
    Say(PlayerHandle),
    /// Visit the cart's block, to run its spawner there.
    Visit(Uuid, BlockPos),
}

/// The read that waits for its answer, and the spawner that waits for its visit.
#[derive(Default)]
pub(crate) struct Run {
    read: Option<(Ticket, Then)>,
    ready: Option<(Uuid, Compound)>,
}

/// The cart with the spawner.
fn find(ctx: &Ctx, world: WorldHandle) -> Result<orewyn::entities::Minecart, Error> {
    ctx.minecarts(world, CART, 2.0)?
        .into_iter()
        .find(|c| c.kind == "spawner_minecart")
        .ok_or_else(|| Error::new("no spawner cart"))
}

impl Run {
    /// `place`, `arm` or `run`.
    pub(crate) fn command(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        what: &str,
    ) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        if what == "place" {
            return ctx.spawn_minecart(world, "spawner_minecart", CART);
        }
        let cart = find(ctx, world)?;
        let target = DataTarget::Entity(cart.id());
        if what == "arm" {
            let id = ("id".into(), Tag::String("minecraft:husk".into()));
            let entity = Tag::Compound(Compound::from([id]));
            // Only the sky of the night passes, as the light rules of the type would
            // refuse a husk at midnight by chance.
            let dim = ("max_inclusive".into(), Tag::Int(7));
            let night = Tag::Compound(Compound::from([dim]));
            let rules = Tag::Compound(Compound::from([("sky_light_limit".into(), night)]));
            let data = Tag::Compound(Compound::from([
                ("entity".into(), entity),
                ("custom_spawn_rules".into(), rules),
            ]));
            ctx.set_data(target, "SpawnData", data)?;
            ctx.set_data(target, "MaxNearbyEntities", Tag::Short(1))?;
        }
        // A read after a write answers what was written.
        let ticket = ctx.fetch_data(target, "{}")?;
        let then = if what == "arm" {
            Then::Say(cmd.player()?)
        } else {
            let at = <[f64; 3]>::from(cart.position).map(|c| c as i32);
            Then::Visit(cart.id(), BlockPos::from(at))
        };
        self.read = Some((ticket, then));
        Ok(())
    }

    /// Does what the read was for with the spawner data of the cart.
    pub(crate) fn read(
        &mut self,
        ctx: &mut Ctx,
        reply: &Answer<alloc::vec::Vec<Tag>>,
    ) -> Result<(), Error> {
        let Some((_, then)) = self.read.take_if(|(ticket, _)| *ticket == reply.ticket) else {
            return Ok(());
        };
        let found = reply
            .result
            .as_ref()
            .map_err(|why| Error::new(why.to_string()))?;
        let Some(Tag::Compound(spawner)) = found.first() else {
            return Err(Error::new("no spawner data"));
        };
        match then {
            Then::Say(player) => ctx.tell(player, "armed"),
            Then::Visit(cart, at) => {
                self.ready = Some((cart, spawner.clone()));
                let world = ctx.world("orewyn:world")?;
                ctx.visit(world, at)
            }
        }
    }

    /// Runs the spawner at `at` as a spawner block runs, and starts the next delay when a mob
    /// appeared.
    pub(crate) fn visited(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
    ) -> Result<(), Error> {
        let Some((cart, spawner)) = self.ready.take() else {
            return Ok(());
        };
        let spawned = crate::attempt(level, at, &spawner)?;
        ctx.info(format!("the cart spawned: {spawned}"));
        if !spawned {
            return Ok(());
        }
        let world = ctx.world("orewyn:world")?;
        ctx.set_data(DataTarget::Entity(cart), "Delay", Tag::Short(200))?;
        let cart = find(ctx, world)?;
        ctx.restart_spawner(world, &cart)
    }
}
