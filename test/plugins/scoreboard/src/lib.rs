//! `/setup` shows Ann's kills in the sidebar, `/report` says what the plugin reads, `/own`
//! and `/back` give one player a sidebar of its own and take it away, and `/use` enables a
//! trigger and uses it twice. `/mark <entities>` scores each of them.
#![no_std]

extern crate alloc;

use alloc::format;

use orewyn::prelude::*;
use orewyn::scoreboard::{DisplaySlot, Objective};

#[orewyn::plugin]
#[derive(Default)]
struct Scores;

#[orewyn::handlers]
impl Scores {
    #[orewyn::command("setup")]
    fn setup(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        ctx.set_objective("kills", &Objective::new("Kills"))?;
        ctx.set_objective("vote", &Objective::new("Vote").trigger())?;
        ctx.set_score("Ann", "kills", 1)?;
        ctx.add_score("Ann", "kills", 2)?;
        ctx.set_score_display(&DisplaySlot::Sidebar, "kills")?;
        Ok(())
    }

    #[orewyn::command("report")]
    fn report(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        let kills = ctx.score("Ann", "kills")?.map(|s| s.value);
        let vote = ctx.score("Ann", "vote")?;
        let shown = ctx.score_display(&DisplaySlot::Sidebar)?;
        let held = ctx.scores("kills")?;
        let names = ctx.objectives()?;
        let names: alloc::vec::Vec<_> = names.iter().map(|o| o.name.as_str()).collect();
        let line = format!(
            "{kills:?} {:?} {shown:?} {held:?} {names:?}",
            vote.map(|s| (s.value, s.enabled)),
        );
        ctx.tell(player, &line)?;
        Ok(())
    }

    #[orewyn::command("own")]
    fn own(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        ctx.sidebar(cmd.player()?, &Text::from("Mine"), &[Text::from("line")])?;
        Ok(())
    }

    #[orewyn::command("back")]
    fn back(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        ctx.clear_sidebar(cmd.player()?)?;
        Ok(())
    }

    #[orewyn::command("use")]
    fn use_trigger(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        ctx.set_trigger("Ann", "vote", true)?;
        ctx.take_trigger_add("Ann", "vote", 5)?;
        ctx.take_trigger_add("Ann", "vote", 5)?;
        Ok(())
    }

    #[orewyn::command("mark <who:entities>")]
    fn mark(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[orewyn::cmd::Entity],
    ) -> Result<(), Error> {
        who.iter()
            .try_for_each(|one| ctx.set_score(&one.uuid, "kills", 7))?;
        Ok(())
    }

    #[orewyn::command("drop")]
    fn drop_all(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        ctx.remove_objective("kills")?;
        Ok(())
    }
}
