//! `/scene` arranges what a test starts from, on public calls only. The tests call it
//! through `common::scene`, which says what each command does.
#![no_std]

extern crate alloc;

use orewyn::cmd::Entity;
use orewyn::prelude::*;

mod blocks;
mod entities;
mod items;
mod view;
mod world;

#[orewyn::plugin]
#[derive(Default)]
struct Scene;

#[orewyn::handlers]
impl Scene {
    /// Two sets in one command, the first of `states` at `first`, then the second.
    #[orewyn::command("scene blocks <in:world> <first:block_pos> <second:block_pos> <states:text>")]
    fn blocks(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        world: &str,
        first: BlockPos,
        second: BlockPos,
        states: &str,
    ) -> Result<(), Error> {
        let world = ctx.world(world)?;
        [first, second]
            .into_iter()
            .zip(states.split(' '))
            .try_for_each(|(at, state)| blocks::set(ctx, world, at, at, state))
    }

    #[orewyn::command("scene fill <in:world> <from:block_pos> <to:block_pos> <state:text>")]
    fn fill(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        world: &str,
        from: BlockPos,
        to: BlockPos,
        state: &str,
    ) -> Result<(), Error> {
        let world = ctx.world(world)?;
        blocks::set(ctx, world, from, to, state)
    }

    /// Breaks a block into its drops, at the end of the tick.
    #[orewyn::command("scene destroy <in:world> <at:block_pos>")]
    fn destroy(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        world: &str,
        at: BlockPos,
    ) -> Result<(), Error> {
        let world = ctx.world(world)?;
        ctx.break_naturally(world, at)
    }

    /// Answers with how many entities a selector finds; the command is refused for none.
    #[orewyn::command("scene count <who:entities>")]
    fn count(&mut self, ctx: &mut Ctx, command: &Command, who: &[Entity]) -> Result<(), Error> {
        command.reply(ctx, &alloc::format!("Count: {}", who.len()));
        Ok(())
    }

    /// Answers with a game rule's value, or with `block <x> <y> <z>` the state there.
    #[orewyn::command("scene ask <in:world> <what:text>")]
    fn ask(
        &mut self,
        ctx: &mut Ctx,
        command: &Command,
        world: &str,
        what: &str,
    ) -> Result<(), Error> {
        let world = ctx.world(world)?;
        let answer = world::ask(ctx, world, what)?;
        command.reply(ctx, &answer);
        Ok(())
    }

    #[orewyn::command("scene stuffed <in:world> <at:block_pos> <length:int(0..32767)>")]
    fn stuffed(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        world: &str,
        at: BlockPos,
        length: i32,
    ) -> Result<(), Error> {
        let world = ctx.world(world)?;
        blocks::stuffed(ctx, world, at, length)
    }

    /// Lays an item on a block, which nobody picks up.
    #[orewyn::command("scene item <in:world> <at:block_pos> <item:text>")]
    fn item(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        world: &str,
        at: BlockPos,
        item: &str,
    ) -> Result<(), Error> {
        let world = ctx.world(world)?;
        entities::item(ctx, world, at, &items::parse(ctx, item)?)
    }

    #[orewyn::command("scene put <in:world> <at:block_pos> <slot:int(0..53)> <item:text>")]
    fn put(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        world: &str,
        at: BlockPos,
        slot: i32,
        item: &str,
    ) -> Result<(), Error> {
        let world = ctx.world(world)?;
        blocks::put(ctx, world, at, slot, items::parse(ctx, item)?)
    }

    #[orewyn::command("scene give <who:players> <count:int(1..99)> <item:text>")]
    fn give(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: &[PlayerHandle],
        count: i32,
        item: &str,
    ) -> Result<(), Error> {
        let item = items::parse(ctx, item)?.count(u8::try_from(count).unwrap_or(1));
        who.iter()
            .try_for_each(|&p| ctx.give_items(p, core::slice::from_ref(&item)))
    }

    /// As `scene give`, with what does not fit owned by the player.
    #[orewyn::command("scene give-owned <who:players> <count:int(1..99)> <item:text>")]
    fn give_owned(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: &[PlayerHandle],
        count: i32,
        item: &str,
    ) -> Result<(), Error> {
        let item = items::parse(ctx, item)?.count(u8::try_from(count).unwrap_or(1));
        who.iter()
            .try_for_each(|&p| ctx.give_items_owned(p, core::slice::from_ref(&item)))
    }

    /// Replaces what one slot of a player holds: 45 is the off hand.
    #[orewyn::command("scene slot <who:players> <slot:int(0..45)> <item:text>")]
    fn slot(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: &[PlayerHandle],
        slot: i32,
        item: &str,
    ) -> Result<(), Error> {
        let item = items::parse(ctx, item)?;
        let slot = u8::try_from(slot).unwrap_or(0);
        who.iter()
            .try_for_each(|&p| ctx.set_slot(p, slot, Some(&item)))
    }

    #[orewyn::command("scene take <who:players> <item:id>")]
    fn take(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: &[PlayerHandle],
        item: &str,
    ) -> Result<(), Error> {
        who.iter().try_for_each(|&p| items::take(ctx, p, item))
    }

    #[orewyn::command("scene turn <who:players> <angles:text>")]
    fn turn(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: &[PlayerHandle],
        angles: &str,
    ) -> Result<(), Error> {
        view::turn(ctx, who, angles)
    }

    #[orewyn::command("scene face <who:players> <from:feet|eyes> <at:position>")]
    fn face(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: &[PlayerHandle],
        from: &str,
        at: Vec3,
    ) -> Result<(), Error> {
        view::face(ctx, who, from, at)
    }

    #[orewyn::command("scene face-entity <who:players> <from:feet|eyes> <target:entity> <to:feet|eyes>")]
    fn face_entity(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: &[PlayerHandle],
        from: &str,
        target: Entity,
        to: &str,
    ) -> Result<(), Error> {
        view::face_entity(ctx, who, from, &target, to)
    }

    #[orewyn::command("scene clear <who:players>")]
    fn clear(&mut self, ctx: &mut Ctx, _: &Command, who: &[PlayerHandle]) -> Result<(), Error> {
        who.iter().try_for_each(|&p| ctx.clear_inventory(p))
    }

    #[orewyn::command("scene recipe <who:players> <change:give|take> <id:text>")]
    fn recipe(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: &[PlayerHandle],
        change: &str,
        id: &str,
    ) -> Result<(), Error> {
        let unlock = change == "give";
        who.iter().try_for_each(|&p| match unlock {
            true => ctx.give_recipe(p, id),
            false => ctx.take_recipe(p, id),
        })
    }

    #[orewyn::command("scene dialog <who:players> <id:id>")]
    fn dialog(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: &[PlayerHandle],
        id: &str,
    ) -> Result<(), Error> {
        who.iter().try_for_each(|&p| ctx.show_named_dialog(p, id))
    }

    #[orewyn::command("scene gamemode <who:players> <mode:survival|creative|adventure|spectator>")]
    fn gamemode(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: &[PlayerHandle],
        mode: &str,
    ) -> Result<(), Error> {
        let mode = GameMode::parse(mode).ok_or_else(|| Error::new("no such game mode"))?;
        who.iter().try_for_each(|&p| ctx.set_game_mode(p, mode))
    }

    #[orewyn::command("scene experience <who:players> <amount:int> <unit:points|levels>")]
    fn experience(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: &[PlayerHandle],
        amount: i32,
        unit: &str,
    ) -> Result<(), Error> {
        who.iter()
            .try_for_each(|&p| ctx.add_experience(p, amount, unit == "levels"))
    }

    #[orewyn::command("scene tell <who:players> <message:text>")]
    fn tell(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: &[PlayerHandle],
        message: &str,
    ) -> Result<(), Error> {
        let text = match message.strip_prefix("translate:") {
            Some(key) => Text::translate(key, []),
            None => Text::plain(message),
        };
        who.iter().try_for_each(|&p| ctx.tell(p, text.clone()))
    }

    #[orewyn::command("scene summon <in:world> <kind:id> <at:position> [data:nbt]")]
    fn summon(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        world: &str,
        kind: &str,
        at: Vec3,
        data: Option<&str>,
    ) -> Result<(), Error> {
        let world = ctx.world(world)?;
        entities::summon(ctx, world, kind, at, data)
    }

    #[orewyn::command("scene teleport <in:world> <who:entities> <at:position> [look:rotation]")]
    fn teleport(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        world: &str,
        who: &[Entity],
        at: Vec3,
        look: Option<Rotation>,
    ) -> Result<(), Error> {
        let world = ctx.world(world)?;
        let look = look.unwrap_or(Rotation {
            yaw: 0.0,
            pitch: 0.0,
        });
        who.iter()
            .try_for_each(|e| ctx.teleport_any(e.uuid, world, at, look))
    }

    #[orewyn::command("scene meet <in:world> <who:entities> <whom:entity>")]
    fn meet(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        world: &str,
        who: &[Entity],
        whom: Entity,
    ) -> Result<(), Error> {
        let world = ctx.world(world)?;
        let look = Rotation {
            yaw: 0.0,
            pitch: 0.0,
        };
        who.iter()
            .try_for_each(|e| ctx.teleport_any(e.uuid, world, whom.position, look))
    }

    #[orewyn::command(
        "scene effect <who:entities> <effect:resource(mob_effect)> <seconds:int(-1..1000000)> <amplifier:int(0..255)> [particles:word]"
    )]
    fn effect(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: &[Entity],
        effect: &str,
        seconds: i32,
        amplifier: i32,
        hidden: Option<&str>,
    ) -> Result<(), Error> {
        entities::effect(ctx, who, effect, seconds, amplifier, hidden.is_none())
    }

    #[orewyn::command("scene gift <who:players> <from:entity> <effect:resource(mob_effect)>")]
    fn gift(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: &[PlayerHandle],
        from: Entity,
        effect: &str,
    ) -> Result<(), Error> {
        who.iter()
            .try_for_each(|&p| ctx.add_effect_from(p, effect, 0, 200, true, from.uuid))
    }

    #[orewyn::command("scene cure <who:entities> [effect:resource(mob_effect)]")]
    fn cure(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: &[Entity],
        effect: Option<&str>,
    ) -> Result<(), Error> {
        who.iter().try_for_each(|e| match effect {
            Some(effect) => ctx.remove_effect_any(e.uuid, effect),
            None => ctx.clear_effects_any(e.uuid),
        })
    }

    #[orewyn::command("scene operator <who:entity> <state:on|off>")]
    fn operator(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: Entity,
        state: &str,
    ) -> Result<(), Error> {
        let player = who.player.ok_or_else(|| Error::new("no player"))?;
        let name = ctx.player_name(player)?;
        match state {
            "on" => ctx.add_operator(who.uuid, &name, None),
            _ => ctx.remove_operator(&name),
        }
    }

    #[orewyn::command("scene tag <who:entities> <tag:word>")]
    fn tag(&mut self, ctx: &mut Ctx, _: &Command, who: &[Entity], tag: &str) -> Result<(), Error> {
        who.iter().try_for_each(|e| ctx.add_tag_any(e.uuid, tag))
    }

    #[orewyn::command("scene kill <who:entities>")]
    fn kill(&mut self, ctx: &mut Ctx, _: &Command, who: &[Entity]) -> Result<(), Error> {
        who.iter().try_for_each(|e| ctx.kill_any(e.uuid))
    }

    #[orewyn::command(
        "scene set <in:world> <setting:gamerule|time|weather|difficulty|border|forceload|freeze> <value:text>"
    )]
    fn set(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        world: &str,
        setting: &str,
        value: &str,
    ) -> Result<(), Error> {
        let world = ctx.world(world)?;
        world::set(ctx, world, setting, value)
    }
}
