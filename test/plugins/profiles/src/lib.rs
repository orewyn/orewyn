//! `/wear <name>` gives an NPC the skin of the named player and tells what the lookup found.
//! `/whois <uuid>` looks up by ID and `/mine` tells the skin that the caller joined with.
#![no_std]

use orewyn::prelude::*;
use orewyn::profiles::{Profile, ProfileError, Profiled, Ticket};
use orewyn::satchel::geom::Vec3;
use orewyn::satchel::npc::Npc;

#[orewyn::plugin]
#[derive(Default)]
struct Profiles {
    /// The open lookups and who asked.
    open: Vec<(Ticket, PlayerHandle)>,
}

#[orewyn::handlers]
impl Profiles {
    #[orewyn::command("wear <name:word>")]
    fn wear(&mut self, ctx: &mut Ctx, cmd: &Command, name: &str) -> Result<(), Error> {
        let player = cmd.player()?;
        match ctx.look_up_profile(name) {
            Ok(ticket) => self.open.push((ticket, player)),
            Err(e) => ctx.tell(player, e.message())?,
        }
        Ok(())
    }

    #[orewyn::command("whois <id:word>")]
    fn whois(&mut self, ctx: &mut Ctx, cmd: &Command, id: &str) -> Result<(), Error> {
        let player = cmd.player()?;
        let ticket = ctx.look_up_profile_by_id(id)?;
        self.open.push((ticket, player));
        Ok(())
    }

    #[orewyn::command("mine")]
    fn mine(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        let skin = ctx.client_info(player)?.skin;
        let said = skin.map_or_else(
            || "no skin".into(),
            |s| format!("skin {} {}", s.value, s.signature),
        );
        ctx.tell(player, &said)?;
        Ok(())
    }

    #[orewyn::profiled]
    fn profiled(&mut self, ctx: &mut Ctx, reply: &Profiled) {
        let Some(at) = self.open.iter().position(|(t, _)| *t == reply.ticket) else {
            return;
        };
        let (_, player) = self.open.remove(at);
        if let Err(e) = answer(ctx, player, &reply.result) {
            ctx.warn(e.message());
        }
    }
}

fn answer(
    ctx: &mut Ctx,
    player: PlayerHandle,
    result: &Result<Profile, ProfileError>,
) -> Result<(), Error> {
    let said = match result {
        Ok(found) => {
            if let Some(skin) = &found.skin {
                let world = ctx.world("orewyn:world")?;
                let mut npc = Npc::new(&found.name, Vec3::new(1.5, 64.0, 1.5));
                npc.skin = Some(skin.clone());
                ctx.spawn_npc(world, 1, &npc)?;
            }
            format!("found {} {}", found.name, found.id)
        }
        Err(ProfileError::Unknown) => "unknown".into(),
        Err(ProfileError::Unavailable) => "unavailable".into(),
        Err(ProfileError::Invalid(e)) => e.message().into(),
    };
    ctx.tell(player, &said)?;
    Ok(())
}
