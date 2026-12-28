//! `views <what>` from the console: writes a block of the default world and logs what it
//! reads, before and after the write is applied, and from a view that it keeps.
#![no_std]

extern crate alloc;

use alloc::format;

use orewyn::prelude::*;

/// A block in a chunk that the plugin keeps loaded.
const AT: [i32; 3] = [0, 64, 0];

#[orewyn::plugin]
#[derive(Default)]
struct Views {
    /// The view that was read before the last write.
    before: u64,
    /// Whether each tick flips the block.
    flipping: bool,
}

impl Views {
    fn say(ctx: &mut Ctx, what: &str) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        let block = ctx.block(world, AT)?.map(|b| b.0);
        let view = ctx.view_number();
        ctx.info(&format!("{what}: block {block:?} in view {view}"));
        Ok(())
    }

    /// Sets the block to stone, or back to air.
    fn flip(ctx: &mut Ctx) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        let stone = ctx.block_state("minecraft:stone")?;
        let now = ctx.block(world, AT)?;
        let next = if now == Some(stone) {
            ctx.block_state("minecraft:air")?
        } else {
            stone
        };
        ctx.set_blocks(world, &[(AT, next)], true)?;
        Ok(())
    }
}

#[orewyn::handlers]
impl Views {
    #[orewyn::command("views <what:word>")]
    fn views(&mut self, ctx: &mut Ctx, _cmd: &Command, what: &str) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        match what {
            "load" => {
                ctx.keep_chunk(world, [0, 0])?;
                Ok(())
            }
            "look" => Self::say(ctx, "look"),
            "write" => {
                self.before = ctx.view_number();
                Self::flip(ctx)?;
                ctx.after_applied("applied")?;
                Self::say(ctx, "asked")
            }
            "keep" => {
                ctx.keep_view("lost")?;
                Self::say(ctx, "kept")
            }
            "latest" => {
                ctx.move_to_latest_view();
                Self::say(ctx, "latest")
            }
            "flip" => {
                self.flipping = !self.flipping;
                if self.flipping {
                    ctx.every("flip", 1)?;
                } else {
                    ctx.cancel("flip")?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    #[orewyn::timer]
    fn timer(&mut self, ctx: &mut Ctx, name: &str) {
        let done = match name {
            "flip" => Self::flip(ctx),
            "applied" => {
                let newer = ctx.view_number() > self.before;
                Self::say(ctx, &format!("applied, newer {newer}"))
            }
            other => Self::say(ctx, other),
        };
        if let Err(e) = done {
            ctx.info(e.message());
        }
    }
}
