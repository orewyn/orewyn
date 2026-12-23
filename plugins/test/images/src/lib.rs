//! `/shot <width> <count>` renders the lobby from above `count` times and tells the
//! size of each picture, or why it was refused.
#![no_std]

use orewyn::images::{Rendered, Ticket, View};
use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Images {
    /// The open renders and who asked.
    open: Vec<(Ticket, PlayerHandle)>,
}

#[orewyn::handlers]
impl Images {
    #[orewyn::command("shot <width:int> <count:int>")]
    fn shot(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        width: i32,
        count: i32,
    ) -> Result<(), Error> {
        let world = ctx.world("orewyn:lobby")?;
        let view = View::orthographic([0.5, 200.0, 0.5], 32.0)
            .looking(180.0, 90.0)
            .size(width.unsigned_abs(), 48);
        for _ in 0..count {
            match ctx.render_image(world, &view) {
                Ok(ticket) => self.open.push((ticket, cmd.sender)),
                Err(e) => ctx.tell(cmd.sender, e.message())?,
            }
        }
        Ok(())
    }

    #[orewyn::rendered]
    fn rendered(&mut self, ctx: &mut Ctx, reply: &Rendered) {
        let Some(at) = self.open.iter().position(|(t, _)| *t == reply.ticket) else {
            return;
        };
        let (_, player) = self.open.remove(at);
        let answer = match &reply.result {
            Ok(png) => describe(png),
            Err(e) => e.message().into(),
        };
        if let Err(e) = ctx.tell(player, &answer) {
            ctx.warn(e.message());
        }
    }
}

/// The size in the header of a PNG file.
fn describe(png: &[u8]) -> String {
    let side = |at: usize| {
        png.get(at..at + 4)
            .and_then(|b| b.try_into().ok())
            .map_or(0, u32::from_be_bytes)
    };
    if png.starts_with(b"\x89PNG\r\n\x1a\n") {
        format!("png {}x{}", side(16), side(20))
    } else {
        "not a png".into()
    }
}
