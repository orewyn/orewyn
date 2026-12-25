//! The test plugin of plugin clicks in messages.

use core::time::Duration;

use orewyn::prelude::*;

use crate::joined;

/// Sends each player who joins a button that works twice within a minute, and
/// says each click.
#[orewyn::plugin(id = "test:button")]
pub struct Buttons;

#[orewyn::handlers(id = "test:button")]
impl Buttons {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if joined(event) {
            let button = text!("[Accept]").on_click(4, "duel", 2, Duration::from_secs(60));
            let _ = ctx.tell_styled(event.player, &button);
        }
    }

    #[orewyn::react("orewyn:player/message-click")]
    fn clicked(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMessageClick>) {
        let c = &r.event;
        if c.plugin == "test:button" {
            let _ = ctx.tell(c.player, &format!("click {} {}", c.id, c.data));
        }
    }
}
