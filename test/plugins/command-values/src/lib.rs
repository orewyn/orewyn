//! The test plugin of the values that command arguments hold as text.
#![no_std]

use orewyn::prelude::*;

#[orewyn::plugin(id = "test:values")]
struct Values;

#[orewyn::handlers(id = "test:values")]
impl Values {
    /// Sends the component.
    #[orewyn::command("shout <what:component>", needs_player)]
    fn shout(&mut self, ctx: &mut Ctx, cmd: &Command, what: &str) -> Result<(), Error> {
        let text = ctx.parse_text(what)?;
        ctx.tell_styled(cmd.player()?, &text)
    }

    #[orewyn::command("gift <what:item>", needs_player)]
    fn gift(&mut self, ctx: &mut Ctx, cmd: &Command, what: &str) -> Result<(), Error> {
        let item = ctx.parse_item(what)?;
        ctx.give_items(cmd.player()?, &[item])
    }

    /// Clears the slots whose items the predicate matches.
    #[orewyn::command("zap <what:item_predicate>", needs_player)]
    fn zap(&mut self, ctx: &mut Ctx, cmd: &Command, what: &str) -> Result<String, Error> {
        let predicate = ctx.parse_item_predicate(what)?;
        let player = cmd.player()?;
        let mut zapped = 0;
        for (slot, item) in ctx.inventory(player)? {
            if predicate.matches(&item) {
                ctx.set_slot(player, slot, None)?;
                zapped += 1;
            }
        }
        Ok(format!("zapped {zapped}"))
    }

    #[orewyn::command("spark <what:particle>")]
    fn spark(&mut self, ctx: &mut Ctx, _cmd: &Command, what: &str) -> Result<String, Error> {
        let particle = ctx.parse_particle(what)?;
        Ok(format!("{} {:?}", particle.name, particle.data))
    }
}
