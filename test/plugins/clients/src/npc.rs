//! The test plugin of `host:npcs`.

use orewyn::prelude::*;
use orewyn::satchel::geom::Vec3;
use orewyn::satchel::npc::Npc;

use crate::joined;

fn guide() -> Npc {
    Npc::new("Guide", Vec3::new(2.5, 64.0, 0.5))
        .facing(90.0, 0.0)
        .skin("c2tpbg==", "c2lnbmVk")
}

/// Asks for more NPCs than a plugin may have, and takes them away in the same
/// tick. Says what the host refused.
fn too_many(ctx: &mut Ctx, world: WorldHandle) -> String {
    let mut number = 1000;
    let refused = loop {
        if let Err(e) = ctx.spawn_npc(world, number, &guide()) {
            break format!("{number}: {e}");
        }
        number += 1;
    };
    for n in 1000..number {
        let _ = ctx.remove_npc(world, n);
    }
    refused
}

/// Spawns an NPC when the first player joins. 10 ticks later it moves and
/// sneaks, 20 ticks later it gets another name, and 30 ticks later it goes.
#[orewyn::plugin(id = "test:npc")]
#[derive(Default)]
pub struct Guide {
    scene: Option<(PlayerHandle, WorldHandle, u64)>,
}

#[orewyn::handlers(id = "test:npc")]
impl Guide {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !joined(event) || self.scene.is_some() {
            return;
        }
        let Ok(world) = ctx.world(&event.world) else {
            return;
        };
        let long = Npc::new("a name too long for it", Vec3::default());
        if let Err(e) = ctx.spawn_npc(world, 2, &long) {
            let _ = ctx.tell(event.player, &format!("{e}"));
        }
        let refused = too_many(ctx, world);
        let _ = ctx.tell(event.player, &refused);
        if ctx.spawn_npc(world, 1, &guide()).is_ok() {
            self.scene = Some((event.player, world, ctx.tick()));
        }
    }

    /// Spawns an NPC, then traps.
    #[orewyn::command("npc boom")]
    fn boom(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let Some((_, world, _)) = self.scene else {
            return Ok(());
        };
        let mut late = guide();
        late.name = "Boomer".into();
        ctx.spawn_npc(world, 3, &late)?;
        panic!("a trap after the spawn of an NPC")
    }

    /// Spawns an NPC that the script never removes.
    #[orewyn::command("npc stay")]
    fn stay(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let Some((_, world, _)) = self.scene else {
            return Ok(());
        };
        let mut stayer = guide();
        stayer.name = "Stayer".into();
        stayer.position.z = 5.5;
        ctx.spawn_npc(world, 4, &stayer)?;
        Ok(())
    }

    #[orewyn::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        let Some((_, world, at)) = self.scene else {
            return;
        };
        let age = ctx.tick().saturating_sub(at);
        let mut moved = guide().sneaking(true);
        moved.position.z = 3.5;
        if age == 10 {
            let _ = ctx.spawn_npc(world, 1, &moved);
        } else if age == 20 {
            moved.name = "Keeper".into();
            let _ = ctx.spawn_npc(world, 1, &moved);
        } else if age == 30 {
            let _ = ctx.remove_npc(world, 1);
        }
    }
}
