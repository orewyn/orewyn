//! `/mobs` spawns three zombies and an armour stand, and builds a wall before the third;
//! `/look` asks about all of them in one call and tells what each sees; `/many <n>` asks
//! about `n` mobs in one call.
#![no_std]

use orewyn::prelude::*;
use orewyn::sensors::{SenseAnswer, SenseQuery, Sensed};

/// The number and the place of each mob: near, far off, behind a wall, and a stand.
const MOBS: [(u32, &str, [f64; 3]); 4] = [
    (1, "zombie", [5.5, 63.0, 0.5]),
    (2, "zombie", [40.5, 63.0, 0.5]),
    (3, "zombie", [-5.5, 63.0, 0.5]),
    (4, "armor_stand", [5.5, 63.0, 3.5]),
];

#[orewyn::plugin]
#[derive(Default)]
struct Sensors {
    /// Who asked last.
    asker: Option<PlayerHandle>,
}

fn names(seen: &[Sensed]) -> String {
    let one = |s: &Sensed| {
        let name = s.number.map_or_else(|| s.kind.clone(), |n| format!("#{n}"));
        let mark = match (s.visible, s.attackable) {
            (_, true) => "!",
            (true, false) => "",
            (false, false) => "?",
        };
        format!("{name}{mark}")
    };
    seen.iter().map(one).collect::<Vec<_>>().join(",")
}

impl Sensors {
    fn ask(
        &mut self,
        ctx: &mut Ctx,
        player: PlayerHandle,
        queries: &[SenseQuery],
    ) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        self.asker = Some(player);
        match ctx.sense(world, queries) {
            Ok(_) => Ok(()),
            Err(e) if orewyn::sensors::is_busy(&e) => ctx.tell(player, "busy"),
            Err(e) => ctx.tell(player, e.message()),
        }
    }
}

#[orewyn::handlers]
impl Sensors {
    #[orewyn::command("mobs")]
    fn mobs(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        let stone = ctx.block_state("minecraft:stone")?;
        let wall: Vec<_> = (-4..=4)
            .flat_map(|z| (63..=66).map(move |y| ([-3, y, z], stone)))
            .collect();
        ctx.set_blocks(world, &wall, false)?;
        for (number, kind, at) in MOBS {
            ctx.spawn_entity(world, number, kind, at, [0.0; 2])?;
        }
        Ok(())
    }

    #[orewyn::command("look")]
    fn look(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        // Nine has no mob, and is told so.
        let queries: Vec<SenseQuery> = [1, 2, 3, 9].map(|n| SenseQuery::new(n, n)).to_vec();
        self.ask(ctx, cmd.player()?, &queries)
    }

    #[orewyn::command("many <count:int>")]
    fn many(&mut self, ctx: &mut Ctx, cmd: &Command, count: i32) -> Result<(), Error> {
        let count = u32::try_from(count).unwrap_or(0);
        let queries: Vec<SenseQuery> = (0..count).map(|n| SenseQuery::new(n, n)).collect();
        self.ask(ctx, cmd.player()?, &queries)
    }

    #[orewyn::sensed]
    fn sensed(&mut self, ctx: &mut Ctx, reply: &Answer<Vec<SenseAnswer>>) {
        let Some(player) = self.asker else {
            return;
        };
        let Ok(answers) = &reply.result else {
            return;
        };
        let lines: Vec<String> = if answers.len() > 9 {
            Vec::from([format!("answered {}", answers.len())])
        } else {
            let line = |a: &SenseAnswer| match &a.senses {
                Some(s) => format!(
                    "{}: players {} entities {}",
                    a.id,
                    names(&s.players),
                    names(&s.entities)
                ),
                None => format!("{}: no mob", a.id),
            };
            answers.iter().map(line).collect()
        };
        for text in lines {
            if let Err(e) = ctx.tell(player, &text) {
                ctx.warn(e.message());
            }
        }
    }
}
