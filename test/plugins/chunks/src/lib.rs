//! Keeps one chunk, `[62, 62]` or what the setting `chunk` says, when a player first comes, and says every world event and every event
//! of that chunk, to the log and to the player.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::prelude::*;

/// The chunk to keep, far from every player of the tests unless the setting says otherwise.
fn kept(ctx: &Ctx) -> [i32; 2] {
    let c = ctx.setting_as("chunk").unwrap_or(62);
    [c, c]
}

#[orewyn::plugin]
#[derive(Default)]
struct Chunks {
    player: Option<PlayerHandle>,
    /// Whether the player's client has had time to join.
    ready: bool,
    /// What happened before then.
    early: Vec<String>,
}

impl Chunks {
    fn say(&mut self, ctx: &mut Ctx, text: String) {
        ctx.info(format!("heard {text}"));
        match self.player.filter(|_| self.ready) {
            Some(p) => drop(ctx.tell(p, &text)),
            None => self.early.push(text),
        }
    }

    fn keep(ctx: &mut Ctx) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        let chunk = kept(ctx);
        ctx.keep_chunk(world, chunk)
    }
}

#[orewyn::handlers]
impl Chunks {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !event.other_world.is_empty() || self.player.is_some() {
            return;
        }
        self.player = Some(event.player);
        drop(ctx.after("report", 15));
        if let Err(e) = Self::keep(ctx) {
            self.say(ctx, format!("failed: {e}"));
        }
        if ctx.setting("arena").is_some() {
            drop(ctx.create_world("test:arena", "0 64 0"));
            drop(ctx.after("unload", 20));
        }
        if let Some(ticks) = ctx.setting_as("release-after") {
            drop(ctx.after("release", ticks));
        }
    }

    /// Force loads the chunks `[from..from + count, 0]`.
    #[orewyn::command("force <from:int> <count:int>")]
    fn force(&mut self, ctx: &mut Ctx, _: &Command, from: i32, count: i32) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        (from..from + count).try_for_each(|x| ctx.add_forced_chunk(world, [x, 0]))?;
        ctx.info(format!("heard forcing {count}"));
        Ok(())
    }

    #[orewyn::command("unforce <from:int> <count:int>")]
    fn unforce(&mut self, ctx: &mut Ctx, _: &Command, from: i32, count: i32) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        (from..from + count).try_for_each(|x| ctx.remove_forced_chunk(world, [x, 0]))?;
        ctx.info(format!("heard unforcing {count}"));
        Ok(())
    }

    #[orewyn::command("forced")]
    fn forced(&mut self, ctx: &mut Ctx, _: &Command) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        let count = ctx.forced_chunks(world)?.len();
        ctx.info(format!("heard {count} forced"));
        Ok(())
    }

    #[orewyn::timer]
    fn timer(&mut self, ctx: &mut Ctx, name: &str) {
        let done = match name {
            "report" => {
                self.ready = true;
                if let Some(p) = self.player {
                    for text in core::mem::take(&mut self.early) {
                        drop(ctx.tell(p, &text));
                    }
                }
                Ok(())
            }
            "unload" => ctx
                .world("test:arena")
                .and_then(|arena| ctx.unload_world(arena)),
            _ => {
                let chunk = kept(ctx);
                ctx.world("orewyn:world")
                    .and_then(|world| ctx.release_chunk(world, chunk))
            }
        };
        if let Err(e) = done {
            self.say(ctx, format!("failed: {e}"));
        }
    }

    #[orewyn::on_world("orewyn:world/loaded")]
    fn loaded(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        self.say(ctx, format!("loaded {}", event.world));
    }

    #[orewyn::on_world("orewyn:world/unloaded")]
    fn unloaded(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        self.say(ctx, format!("unloaded {}", event.world));
    }

    #[orewyn::on_world("orewyn:world/chunk-loaded")]
    fn chunk_loaded(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        self.chunk(ctx, "chunk-loaded", event);
    }

    #[orewyn::on_world("orewyn:world/chunk-unloaded")]
    fn chunk_unloaded(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        self.chunk(ctx, "chunk-unloaded", event);
    }

    #[orewyn::on_world("orewyn:world/chunk-generated")]
    fn chunk_generated(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        self.chunk(ctx, "chunk-generated", event);
    }

    fn chunk(&mut self, ctx: &mut Ctx, what: &str, event: &WorldEvent) {
        let [x, z] = kept(ctx);
        if event.chunk == Some(ChunkPos { x, z }) {
            self.say(ctx, format!("{what} {} {x} {z}", event.world));
        }
    }
}
