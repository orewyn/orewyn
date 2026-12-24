//! The test plugin that says what a player hits and uses.

use orewyn::prelude::*;
use orewyn::satchel::geom::Vec3;
use orewyn::satchel::npc::Npc;

/// Says each hit and use to the player, and spawns the plugin's own targets.
#[orewyn::plugin(id = "test:hits")]
#[derive(Default)]
pub(crate) struct Hits;

fn named(target: &HitTarget) -> String {
    match target {
        HitTarget::Player(_) => "player".to_owned(),
        HitTarget::Entity(e) => format!("{} {:?} {}", e.kind, e.plugin, e.number),
    }
}

#[orewyn::handlers(id = "test:hits")]
impl Hits {
    #[orewyn::command("hits spawn", needs_player)]
    fn spawn(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        ctx.spawn_npc(world, 2, &Npc::new("Guide", Vec3::new(2.5, 63.0, 0.5)))?;
        ctx.spawn_entity(world, 1, "interaction", [-1.5, 63.0, 0.5], [0.0, 0.0])
    }

    #[orewyn::react("orewyn:player/attack")]
    fn attack(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerAttack>) {
        let text = format!("attack {}", named(&r.event.target));
        let _ = ctx.tell(r.event.player, &text);
    }

    #[orewyn::react("orewyn:player/interact-entity")]
    fn interact(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerInteractEntity>) {
        let hand = if r.event.hand == Hand::Off {
            "Off"
        } else {
            "Main"
        };
        let text = format!("use {hand} {}", named(&r.event.target));
        let _ = ctx.tell(r.event.player, &text);
    }
}
