//! The test plugin of what an NPC does besides standing there.

use orewyn::entities::EntityData;
use orewyn::npcs::{NpcForm, NpcPose};
use orewyn::prelude::*;
use orewyn::satchel::geom::Vec3;
use orewyn::satchel::npc::Npc;

use crate::joined;

fn actor() -> Npc {
    Npc::new("Actor", Vec3::new(2.5, 64.0, 0.5)).skin("c2tpbg==", "c2lnbmVk")
}

/// Spawns an NPC when the first player joins, and acts on it when told to.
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

    fn look(&self, ctx: &mut Ctx, form: &NpcForm) -> Result<(), Error> {
        let Some(world) = self.world else {
            return Ok(());
        };
        ctx.npc_look(world, 1, form)
    }

    #[orewyn::command("act lamb")]
    fn lamb(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let lamb = NpcForm::new("sheep").baby().color("pink").scale(2.0);
        self.look(ctx, &lamb)
    }

    #[orewyn::command("act smith")]
    fn smith(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let smith = NpcForm::new("villager").profession("toolsmith").level(5);
        self.look(ctx, &smith.pose(NpcPose::Sleeping))
    }

    #[orewyn::command("act calf")]
    fn calf(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        self.look(ctx, &NpcForm::new("cow").variant("warm"))
    }

    #[orewyn::command("act apple")]
    fn apple(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let stack = EntityData::new().item(Item::new("apple"));
        self.look(ctx, &NpcForm::new("item").display(stack))
    }

    #[orewyn::command("act sign")]
    fn sign(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let text = EntityData::new().text(&text!("Hi")).scale([2.0; 3]);
        self.look(ctx, &NpcForm::new("text_display").display(text))
    }

    #[orewyn::command("act art")]
    fn art(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        self.look(ctx, &NpcForm::new("painting"))
    }

    #[orewyn::command("act giant")]
    fn giant(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        self.look(ctx, &NpcForm::new("player").scale(3.0))
    }

    /// Says why the host refuses looks that the kinds do not have.
    #[orewyn::command("act wrong", needs_player)]
    fn wrong(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let wrong = [
            NpcForm::new("cow").color("red"),
            NpcForm::new("creeper").baby(),
            NpcForm::new("sheep").color("teal"),
            NpcForm::new("player").baby(),
            NpcForm::new("unicorn"),
        ];
        for form in wrong {
            if let Err(e) = self.look(ctx, &form) {
                ctx.tell(cmd.player()?, &format!("{e}"))?;
            }
        }
        Ok(())
    }

    /// Spawns the NPC again where it is, which keeps its look.
    #[orewyn::command("act again")]
    fn again(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let Some(world) = self.world else {
            return Ok(());
        };
        ctx.spawn_npc(world, 1, &actor().sneaking(true))
    }

    #[orewyn::react("orewyn:player/attack")]
    fn attacked(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerAttack>) {
        if let HitTarget::Entity(hit) = &r.event.target {
            let told = format!("hit {} {}", hit.kind, hit.number);
            let _ = ctx.tell(r.event.player, &told);
        }
    }

    #[orewyn::command("act mirror")]
    fn mirror(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let Some(world) = self.world else {
            return Ok(());
        };
        ctx.npc_viewer_skin(world, 1, true)
    }
}
