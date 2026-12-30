//! A plugin that puts parrots on the left shoulder of the first player online and takes them
//! off again (issue #2508).
#![no_std]

extern crate alloc;

use alloc::format;

use orewyn::cmd::Entity;
use orewyn::entities::Shoulder;
use orewyn::nbt_data::Tag;
use orewyn::prelude::*;

#[orewyn::plugin(id = "test:shoulders")]
#[derive(Default)]
struct Shoulders;

const WORLD: &str = "orewyn:world";

fn first(ctx: &mut Ctx) -> Result<PlayerHandle, Error> {
    let online = ctx.online_players()?;
    online
        .first()
        .copied()
        .ok_or_else(|| Error::new("no player"))
}

#[orewyn::handlers(id = "test:shoulders")]
impl Shoulders {
    #[orewyn::command("perch <parrots:entities>")]
    fn perch(&mut self, ctx: &mut Ctx, _: &Command, parrots: &[Entity]) -> Result<(), Error> {
        let (world, player) = (ctx.world(WORLD)?, first(ctx)?);
        for parrot in parrots {
            ctx.move_to_shoulder(world, parrot.uuid, player, Shoulder::Left)?;
        }
        Ok(())
    }

    /// Tells the player the variant of what sits on the left shoulder.
    #[orewyn::command("peek")]
    fn peek(&mut self, ctx: &mut Ctx, _: &Command) -> Result<(), Error> {
        let player = first(ctx)?;
        let rider = ctx.shoulder(player, Shoulder::Left)?;
        let variant = rider.as_ref().and_then(|r| match r.get("Variant") {
            Some(Tag::Int(variant)) => Some(*variant),
            _ => None,
        });
        ctx.tell(player, &format!("shoulder {variant:?}"))
    }

    #[orewyn::command("shake")]
    fn shake(&mut self, ctx: &mut Ctx, _: &Command) -> Result<(), Error> {
        let (world, player) = (ctx.world(WORLD)?, first(ctx)?);
        ctx.take_off_shoulder(world, player, Shoulder::Left, [2.5, 64.0, 2.5])
    }
}
