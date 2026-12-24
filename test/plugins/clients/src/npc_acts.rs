//! The test plugin of what an NPC does besides standing there.

use orewyn::prelude::*;
use orewyn::satchel::geom::Vec3;
use orewyn::satchel::npc::Npc;

use crate::joined;

fn actor() -> Npc {
    Npc::new("Actor", Vec3::new(2.5, 64.0, 0.5)).skin("c2tpbg==", "c2lnbmVk")
}

/// Spawns an NPC when the first player joins, acts on it when told to and says
/// who clicks it.
#[orewyn::plugin(id = "test:npc-acts")]
#[derive(Default)]
pub struct Actor {
    world: Option<WorldHandle>,
}

impl Actor {
    fn turn(&self, ctx: &mut Ctx, viewer: PlayerHandle, yaw: f32) -> Result<(), Error> {
        let Some(world) = self.world else {
            return Ok(());
        };
        ctx.turn_npc(world, 1, viewer, (yaw, 0.0))
    }
}

#[orewyn::handlers(id = "test:npc-acts")]
impl Actor {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if joined(event)
            && self.world.is_none()
            && let Ok(world) = ctx.world(&event.world)
            && ctx.spawn_npc(world, 1, &actor()).is_ok()
        {
            self.world = Some(world);
        }
    }

    #[orewyn::react("orewyn:player/npc-click")]
    fn clicked(&mut self, ctx: &mut Ctx, click: &Reaction<PlayerNpcClick>) {
        let event = click.event;
        let text = format!(
            "{} {} {:?} {}",
            event.plugin, event.npc, event.hand, event.attack
        );
        let _ = ctx.tell(event.player, &text);
    }

    #[orewyn::command("act dress")]
    fn dress(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let Some(world) = self.world else {
            return Ok(());
        };
        let worn = [
            (NpcSlot::MainHand, Item::new("iron_sword")),
            (NpcSlot::Head, Item::new("iron_helmet")),
        ];
        ctx.equip_npc(world, 1, &worn)
    }

    #[orewyn::command("act redress")]
    fn redress(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let Some(world) = self.world else {
            return Ok(());
        };
        let worn = [
            (NpcSlot::Head, Item::new("iron_helmet")),
            (NpcSlot::MainHand, Item::new("iron_sword")),
        ];
        ctx.equip_npc(world, 1, &worn)
    }

    #[orewyn::command("act undress")]
    fn undress(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let Some(world) = self.world else {
            return Ok(());
        };
        ctx.equip_npc(world, 1, &[])
    }

    #[orewyn::command("act nameless")]
    fn nameless(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let Some(world) = self.world else {
            return Ok(());
        };
        ctx.show_npc_name(world, 1, false)
    }

    #[orewyn::command("act named")]
    fn named(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let Some(world) = self.world else {
            return Ok(());
        };
        ctx.show_npc_name(world, 1, true)
    }

    #[orewyn::command("act play")]
    fn play(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let Some(world) = self.world else {
            return Ok(());
        };
        ctx.animate_npc(world, 1, NpcAnimation::SwingOffHand)?;
        ctx.animate_npc(world, 1, NpcAnimation::Hurt)
    }

    #[orewyn::command("act east", needs_player)]
    fn east(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        self.turn(ctx, cmd.player()?, -90.0)
    }

    #[orewyn::command("act west", needs_player)]
    fn west(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        self.turn(ctx, cmd.player()?, 90.0)
    }

    #[orewyn::command("act mirror")]
    fn mirror(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let Some(world) = self.world else {
            return Ok(());
        };
        ctx.npc_viewer_skin(world, 1, true)
    }
}
