//! The test plugin of the tab list: a command for each change.

use orewyn::display::TabEntry;
use orewyn::prelude::*;

/// Answers `tab header`, `tab mine`, `tab set`, `tab hide` and `tab boom`.
#[orewyn::plugin(id = "test:tablist")]
pub(crate) struct TabList;

#[orewyn::handlers(id = "test:tablist")]
impl TabList {
    /// Sets the header and footer of everyone.
    #[orewyn::command("tab header <text:word>")]
    fn header(&mut self, ctx: &mut Ctx, _cmd: &Command, text: &str) -> Result<(), Error> {
        ctx.tab_header_all(&Text::plain(text), &text!("below"))
    }

    /// Sets the header of everyone, then traps.
    #[orewyn::command("tab boom")]
    fn boom(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        ctx.tab_header_all(&text!("boom"), &text!(""))?;
        panic!("a trap after a change of the tab list")
    }

    /// Sets the header of the sender alone.
    #[orewyn::command("tab mine <text:word>", needs_player)]
    fn mine(&mut self, ctx: &mut Ctx, cmd: &Command, text: &str) -> Result<(), Error> {
        ctx.tab_header(cmd.player()?, &Text::plain(text), &text!(""))
    }

    /// Renames players and places them in the list.
    #[orewyn::command("tab set <who:players> <name:word> <order:int>")]
    fn set(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[PlayerHandle],
        name: &str,
        order: i32,
    ) -> Result<(), Error> {
        let entry = TabEntry::new()
            .name(text!("{name}").color("gold"))
            .order(order);
        who.iter().try_for_each(|&p| ctx.tab_entry(p, &entry))
    }

    /// Takes players off the sender's own list.
    #[orewyn::command("tab hide <who:players>", needs_player)]
    fn hide(&mut self, ctx: &mut Ctx, cmd: &Command, who: &[PlayerHandle]) -> Result<(), Error> {
        let entry = TabEntry::new().listed(false);
        who.iter()
            .try_for_each(|&p| ctx.tab_entry_for(cmd.player()?, p, &entry))
    }
}
