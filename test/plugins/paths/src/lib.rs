//! `/walk` asks for one path over the ground of a flat world and tells how it goes;
//! `/wall` builds a wall across it first; `/many <n>` asks for `n` paths in one call.
#![no_std]

use orewyn::paths::{PathAnswer, PathMode, PathQuery};
use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Paths {
    /// Who asked last.
    asker: Option<PlayerHandle>,
    /// Answers that `/many` waits for, and how many came.
    wanted: usize,
    got: usize,
}

/// From the middle of the world's ground, five blocks to the east.
fn query(id: u32) -> PathQuery {
    PathQuery::new(id, PathMode::Walk, [0.5, 63.0, 0.5], 0.6, 1.95, [5, 63, 0])
}

impl Paths {
    fn ask(&mut self, ctx: &mut Ctx, player: PlayerHandle, count: u32) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        let queries: Vec<PathQuery> = (0..count).map(query).collect();
        self.asker = Some(player);
        match ctx.find_paths(world, &queries) {
            Ok(_) => Ok(()),
            Err(e) if orewyn::paths::is_busy(&e) => ctx.tell(player, &format!("busy {count}")),
            Err(e) => ctx.tell(player, e.message()),
        }
    }
}

#[orewyn::handlers]
impl Paths {
    #[orewyn::command("walk")]
    fn walk(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        self.wanted = 0;
        self.ask(ctx, cmd.player()?, 1)
    }

    #[orewyn::command("wall")]
    fn wall(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        let stone = ctx.block_state("minecraft:stone")?;
        let wall: Vec<_> = (-3..=3)
            .flat_map(|z| [([2, 63, z], stone), ([2, 64, z], stone)])
            .collect();
        ctx.set_blocks(world, &wall, false)?;
        self.wanted = 0;
        self.ask(ctx, cmd.player()?, 1)
    }

    #[orewyn::command("many <count:int>")]
    fn many(&mut self, ctx: &mut Ctx, cmd: &Command, count: i32) -> Result<(), Error> {
        let count = u32::try_from(count).unwrap_or(0);
        if self.wanted == 0 {
            self.wanted = usize::try_from(count).unwrap_or(0);
            self.got = 0;
        }
        self.ask(ctx, cmd.player()?, count)
    }

    #[orewyn::pathed]
    fn pathed(&mut self, ctx: &mut Ctx, reply: &Answer<Vec<PathAnswer>>) {
        let Some(player) = self.asker else {
            return;
        };
        let Ok(answers) = &reply.result else {
            return;
        };
        let answer = if self.wanted == 0 {
            let Some(path) = answers.first().and_then(|a| a.path.as_ref()) else {
                return;
            };
            let aside = path.nodes.iter().map(|n| n[2].abs()).max().unwrap_or(0);
            format!("reached {} around {}", path.reached, aside > 3)
        } else {
            self.got += answers.len();
            if self.got < self.wanted {
                return;
            }
            format!("answered {}", self.got)
        };
        if let Err(e) = ctx.tell(player, &answer) {
            ctx.warn(e.message());
        }
    }
}
