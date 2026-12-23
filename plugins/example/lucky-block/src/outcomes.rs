//! What can come out of a lucky block.

use orewyn::prelude::*;

/// One result of opening a lucky block.
#[derive(Debug, Clone, Copy)]
pub enum Outcome {
    /// The block turns into a pile of gold.
    Jackpot,
    /// The player may fly.
    Wings,
    /// The player is thrown high into the air.
    Sky,
    /// The player is locked in a glass box until the block comes back.
    Cage,
    /// Nothing at all.
    Dud,
}

/// Every outcome, with the name that the `outcome` setting uses.
const ALL: [(&str, Outcome); 5] = [
    ("jackpot", Outcome::Jackpot),
    ("wings", Outcome::Wings),
    ("sky", Outcome::Sky),
    ("cage", Outcome::Cage),
    ("dud", Outcome::Dud),
];

/// How far up `Sky` throws.
const SKY_HEIGHT: f64 = 20.0;

/// The block states that the outcomes place.
#[derive(Clone, Copy)]
pub struct Palette {
    pub air: BlockState,
    pub lucky: BlockState,
    gold: BlockState,
    glass: BlockState,
}

impl Palette {
    pub fn load(ctx: &mut Ctx) -> Result<Self, Error> {
        Ok(Self {
            air: ctx.block_state("minecraft:air")?,
            lucky: ctx.block_state("minecraft:sponge")?,
            gold: ctx.block_state("minecraft:gold_block")?,
            glass: ctx.block_state("minecraft:glass")?,
        })
    }
}

/// Blocks to set, each with its position.
pub type Blocks = Vec<([i32; 3], BlockState)>;

/// What an outcome changes in the world: now, and when the lucky block comes back.
pub struct Changes {
    pub now: Blocks,
    pub later: Blocks,
}

impl Outcome {
    /// The outcome with this name, or else the one that `roll` picks.
    pub fn choose(forced: Option<&str>, roll: u64) -> Self {
        forced
            .and_then(|name| ALL.iter().find(|(n, _)| *n == name))
            .map_or_else(
                || ALL[usize::try_from(roll).unwrap_or(0) % ALL.len()].1,
                |(_, outcome)| *outcome,
            )
    }

    const fn words(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Jackpot => ("JACKPOT!", "gold", "Jackpot! A pile of gold."),
            Self::Wings => ("Wings!", "aqua", "You may fly now: press jump twice."),
            Self::Sky => ("Up you go!", "green", "Lucky blocks can throw."),
            Self::Cage => (
                "Trapped!",
                "red",
                "A glass cage. It opens when the block is back.",
            ),
            Self::Dud => ("Nothing...", "gray", "An empty lucky block. Try another."),
        }
    }

    /// Does to the player what the outcome says and returns what it does to the world at
    /// `at`, where the lucky block was.
    pub fn apply(
        self,
        ctx: &mut Ctx,
        blocks: Palette,
        player: PlayerHandle,
        at: [i32; 3],
    ) -> Result<Changes, Error> {
        let (title, color, message) = self.words();
        ctx.title(
            player,
            &Text::plain(title).color(color),
            &Text::plain(""),
            [5, 30, 10],
        )?;
        ctx.tell(player, message)?;
        let [x, y, z] = at;
        let centre = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
        ctx.particle(
            player,
            "minecraft:happy_villager",
            centre,
            [0.5, 1.0, 0.5],
            30,
        )?;
        let mut changes = Changes {
            now: vec![(at, blocks.air)],
            later: vec![(at, blocks.lucky)],
        };
        match self {
            Self::Jackpot => {
                let top = [x, y + 1, z];
                changes.now = vec![(at, blocks.gold), (top, blocks.gold)];
                changes.later.push((top, blocks.air));
            }
            Self::Wings => {
                let mut abilities = ctx.abilities(player)?;
                abilities.may_fly = true;
                ctx.set_abilities(player, abilities)?;
            }
            Self::Sky => {
                let [cx, cy, cz] = centre;
                ctx.teleport(player, [cx, cy + SKY_HEIGHT, cz], [0.0, 0.0])?;
            }
            Self::Cage => {
                ctx.teleport(player, centre, [0.0, 0.0])?;
                for wall in cage(at) {
                    changes.now.push((wall, blocks.glass));
                    changes.later.push((wall, blocks.air));
                }
            }
            Self::Dud => {}
        }
        Ok(changes)
    }
}

/// The walls and roof of a box for one player standing at `[x, y, z]`.
fn cage([x, y, z]: [i32; 3]) -> impl Iterator<Item = [i32; 3]> {
    let walls = [y, y + 1].into_iter().flat_map(move |h| {
        (-1..=1)
            .flat_map(move |dx| (-1..=1).map(move |dz| (dx, dz)))
            .filter(|d| *d != (0, 0))
            .map(move |(dx, dz)| [x + dx, h, z + dz])
    });
    walls.chain([[x, y + 2, z]])
}
