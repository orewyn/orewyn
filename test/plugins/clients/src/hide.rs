//! The test plugin of hiding: a command for each change. The sender is the viewer.

use orewyn::prelude::*;
use orewyn::satchel::geom::Vec3;
use orewyn::satchel::npc::Npc;

/// Answers the `vis` commands.
#[orewyn::plugin(id = "test:hide")]
pub(crate) struct Hiding;

/// Where the test players join.
const WORLD: &str = "orewyn:lobby";

#[orewyn::handlers(id = "test:hide")]
impl Hiding {
    #[orewyn::command("vis hide <who:players>", needs_player)]
    fn hide(&mut self, ctx: &mut Ctx, cmd: &Command, who: &[PlayerHandle]) -> Result<(), Error> {
        who.iter()
            .try_for_each(|&p| ctx.hide_player(cmd.player()?, p, false))
    }

    #[orewyn::command("vis unlist <who:players>", needs_player)]
    fn unlist(&mut self, ctx: &mut Ctx, cmd: &Command, who: &[PlayerHandle]) -> Result<(), Error> {
        who.iter()
            .try_for_each(|&p| ctx.hide_player(cmd.player()?, p, true))
    }

    #[orewyn::command("vis show <who:players>", needs_player)]
    fn show(&mut self, ctx: &mut Ctx, cmd: &Command, who: &[PlayerHandle]) -> Result<(), Error> {
        who.iter()
            .try_for_each(|&p| ctx.show_player(cmd.player()?, p))
    }

    #[orewyn::command("vis vanish", needs_player)]
    fn vanish(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        ctx.hide_player_from_all(cmd.player()?, true)
    }

    #[orewyn::command("vis back", needs_player)]
    fn back(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        ctx.show_player_to_all(cmd.player()?)
    }

    /// Plays a sound that follows each of `who` to the sender.
    #[orewyn::command("vis sound <who:players>", needs_player)]
    fn sound(&mut self, ctx: &mut Ctx, cmd: &Command, who: &[PlayerHandle]) -> Result<(), Error> {
        let sound = Sound::new("entity.player.burp");
        who.iter()
            .try_for_each(|&p| ctx.play_sound_from(cmd.player()?, p, &sound))
    }

    /// Spawns NPC 1 and entity 1 in the sender's world.
    #[orewyn::command("vis spawn", needs_player)]
    fn spawn(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        ctx.spawn_npc(world, 1, &Npc::new("Guide", Vec3::new(2.5, 64.0, 0.5)))?;
        ctx.spawn_entity(world, 1, "armor_stand", [-1.5, 64.0, 0.5], [0.0, 0.0])
    }

    /// Hides both from everyone, then shows them to the sender alone.
    #[orewyn::command("vis mine", needs_player)]
    fn mine(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let (world, player) = (ctx.world(WORLD)?, cmd.player()?);
        ctx.hide_npc_from_all(world, 1)?;
        ctx.hide_entity_from_all(world, 1)?;
        ctx.show_npc(world, 1, player)?;
        ctx.show_entity(world, 1, player)
    }

    /// Hides both from the sender.
    #[orewyn::command("vis things", needs_player)]
    fn things(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let (world, player) = (ctx.world(WORLD)?, cmd.player()?);
        ctx.hide_npc(world, 1, player)?;
        ctx.hide_entity(world, 1, player)
    }
}
