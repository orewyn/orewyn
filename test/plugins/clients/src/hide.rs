//! The test plugin of hiding and outlining: a command for each change. The sender is the
//! viewer.

use orewyn::display::board::Team;
use orewyn::npcs::NpcForm;
use orewyn::prelude::*;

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

    /// Says who is listed to the sender, or to the console.
    #[orewyn::command("vis listed")]
    fn listed(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let listed = ctx.players_listed_to(cmd.player().ok())?;
        let names: Vec<String> = listed.into_iter().map(|p| p.name).collect();
        cmd.succeed(ctx, format!("listed {}", names.join(" ")));
        Ok(())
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

    #[orewyn::command("vis glow <who:players> <color:word>", needs_player)]
    fn glow(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        who: &[PlayerHandle],
        color: &str,
    ) -> Result<(), Error> {
        who.iter()
            .try_for_each(|&p| ctx.outline_player(cmd.player()?, p, color))
    }

    #[orewyn::command("vis unglow <who:players>", needs_player)]
    fn unglow(&mut self, ctx: &mut Ctx, cmd: &Command, who: &[PlayerHandle]) -> Result<(), Error> {
        who.iter()
            .try_for_each(|&p| ctx.clear_player_outline(cmd.player()?, p))
    }

    #[orewyn::command("vis disguise <who:players> <kind:word>", needs_player)]
    fn disguise(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        who: &[PlayerHandle],
        kind: &str,
    ) -> Result<(), Error> {
        let form = NpcForm::new(kind);
        who.iter()
            .try_for_each(|&p| ctx.disguise_player(cmd.player()?, p, &form))
    }

    #[orewyn::command("vis disguise-all <who:players> <kind:word>", needs_player)]
    fn disguise_all(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[PlayerHandle],
        kind: &str,
    ) -> Result<(), Error> {
        let form = NpcForm::new(kind);
        who.iter()
            .try_for_each(|&p| ctx.disguise_player_for_all(p, &form))
    }

    #[orewyn::command("vis undisguise <who:players>", needs_player)]
    fn undisguise(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        who: &[PlayerHandle],
    ) -> Result<(), Error> {
        who.iter()
            .try_for_each(|&p| ctx.clear_player_disguise(cmd.player()?, p))
    }

    /// Shows the sender a helmet of `item` on `who`, and nothing on its chest.
    #[orewyn::command("vis dress <who:players> <item:word>", needs_player)]
    fn dress(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        who: &[PlayerHandle],
        item: &str,
    ) -> Result<(), Error> {
        let worn = [
            (EquipmentSlot::Head, Some(Item::new(item))),
            (EquipmentSlot::Chest, None),
        ];
        who.iter()
            .try_for_each(|&p| ctx.show_player_gear(cmd.player()?, p, &worn))
    }

    /// Shows everyone a `item` in the main hand of `who`.
    #[orewyn::command("vis arm <who:players> <item:word>", needs_player)]
    fn arm(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[PlayerHandle],
        item: &str,
    ) -> Result<(), Error> {
        let held = [(EquipmentSlot::MainHand, Some(Item::new(item)))];
        who.iter()
            .try_for_each(|&p| ctx.show_player_gear_for_all(p, &held))
    }

    #[orewyn::command("vis undress <who:players>", needs_player)]
    fn undress(&mut self, ctx: &mut Ctx, cmd: &Command, who: &[PlayerHandle]) -> Result<(), Error> {
        who.iter()
            .try_for_each(|&p| ctx.clear_player_gear(cmd.player()?, p))
    }

    /// Outlines NPC 1 and entity 1 for everyone.
    #[orewyn::command("vis glow-things <color:word>", needs_player)]
    fn glow_things(&mut self, ctx: &mut Ctx, _cmd: &Command, color: &str) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        ctx.outline_npc_for_all(world, 1, color)?;
        ctx.outline_entity_for_all(world, 1, color)
    }

    #[orewyn::command("vis unglow-things", needs_player)]
    fn unglow_things(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        ctx.clear_npc_outline_for_all(world, 1)?;
        ctx.clear_entity_outline_for_all(world, 1)
    }

    /// Puts `who` in a team of the sender's client, with a prefix.
    #[orewyn::command("vis team <who:word>", needs_player)]
    fn team(&mut self, ctx: &mut Ctx, cmd: &Command, who: &str) -> Result<(), Error> {
        let team = Team::new()
            .prefix(text!("[Blue] "))
            .color("blue")
            .member(who);
        ctx.team(cmd.player()?, "blue", &team)
    }
}
