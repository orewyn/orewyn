//! What the test does with a spawner minecart: places one, writes its spawner data and runs
//! its spawner once.

use alloc::string::ToString;

use orewyn::nbt_data::{Compound, DataTarget, Tag};
use orewyn::prelude::*;
use orewyn::{Answer, Ticket, Uuid};

/// Where the cart stands, on a rail of the test.
const CART: [f64; 3] = [2.5, 63.0, 2.5];

/// What the answer to a read is for.
enum Then {
    /// Say that the cart has its data.
    Say(PlayerHandle),
    /// Spawn the mob there, and set the next delay in the cart.
    Spawn(Uuid, [f64; 3]),
}

/// The read that waits for its answer.
#[derive(Default)]
pub(crate) struct Run(Option<(Ticket, Then)>);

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
        let carts = ctx.minecarts(world, CART, 2.0)?;
        let cart = carts
            .iter()
            .find(|c| c.kind == "spawner_minecart")
            .ok_or_else(|| Error::new("no spawner cart"))?;
        let target = DataTarget::Entity(cart.id());
        if what == "arm" {
            let id = ("id".into(), Tag::String("minecraft:husk".into()));
            let entity = Tag::Compound(Compound::from([id]));
            let data = Tag::Compound(Compound::from([("entity".into(), entity)]));
            ctx.set_data(target, "SpawnData", data)?;
        }
        // A read after a write answers what was written.
        let ticket = ctx.fetch_data(target, "SpawnData.entity.id")?;
        let then = if what == "arm" {
            Then::Say(cmd.player()?)
        } else {
            let [x, y, z] = <[f64; 3]>::from(cart.position);
            Then::Spawn(cart.id(), [x + 2.0, y, z])
        };
        self.0 = Some((ticket, then));
        Ok(())
    }

    /// Does what the read was for with the type of the mob that the spawner data names.
    pub(crate) fn read(&mut self, ctx: &mut Ctx, reply: &Answer<Vec<Tag>>) -> Result<(), Error> {
        let Some((_, then)) = self.0.take_if(|(ticket, _)| *ticket == reply.ticket) else {
            return Ok(());
        };
        let found = reply
            .result
            .as_ref()
            .map_err(|why| Error::new(why.to_string()))?;
        let Some(Tag::String(id)) = found.first() else {
            return Err(Error::new("no spawn data"));
        };
        let (cart, at) = match then {
            Then::Say(player) => return ctx.tell(player, "armed"),
            Then::Spawn(cart, at) => (cart, at),
        };
        let world = ctx.world("orewyn:world")?;
        ctx.summon(world, id.trim_start_matches("minecraft:"), at, 0.0, None)?;
        ctx.set_data(DataTarget::Entity(cart), "Delay", Tag::Short(200))
    }
}
