//! The fixture's entities: each one is summoned on its own spot of a roofed platform,
//! made so that ticking neither moves nor removes it.

mod effects;
mod gear;
mod mobs;
mod objects;

use super::{Era, Y};

/// Keeps a mob where it is and alive.
const MOB: &str = "PersistenceRequired:1b,NoAI:1b,NoGravity:1b,Invulnerable:1b,Silent:1b";
/// Keeps anything else where it is and alive.
const STILL: &str = "NoGravity:1b,Invulnerable:1b";

/// The first row of spots; the blocks stand at z = 0.
const FIRST_Z: i32 = 10;
const FIRST_X: i32 = -48;
const SPACING: i32 = 4;
const PER_ROW: usize = 24;

/// One summon. The spot's block position replaces `{x}`, `{y}` and `{z}` in `nbt`.
pub struct Summon {
    pub id: &'static str,
    pub nbt: String,
    /// The block that has to stand north of the spot, or on it (`z` offset).
    pub block: Option<(&'static str, i32)>,
}

impl Summon {
    fn new(id: &'static str, nbt: String) -> Self {
        Self {
            id,
            nbt,
            block: None,
        }
    }

    fn mob(id: &'static str, extra: &str) -> Self {
        Self::new(id, join(MOB, extra))
    }

    fn still(id: &'static str, extra: &str) -> Self {
        Self::new(id, join(STILL, extra))
    }

    fn with_block(mut self, block: &'static str, dz: i32) -> Self {
        self.block = Some((block, dz));
        self
    }
}

fn join(base: &str, extra: &str) -> String {
    if extra.is_empty() {
        base.to_owned()
    } else {
        format!("{base},{extra}")
    }
}

/// The commands that build the platform and summon the entities.
pub fn commands(era: Era) -> Vec<(String, &'static str)> {
    let mut summons = mobs::all(era);
    summons.extend(objects::all(era));
    summons.extend(effects::all(era));
    let rows = summons.len().div_ceil(PER_ROW);
    let end_z = FIRST_Z + SPACING * i32::try_from(rows).unwrap_or(0);
    let end_x = FIRST_X + SPACING * i32::try_from(PER_ROW).unwrap_or(0);
    // A floor to stand on and a roof, so that nothing burns in the sun.
    let mut out: Vec<(String, &'static str)> = [Y - 1, Y + 6]
        .map(|y| {
            let fill = format!("fill {FIRST_X} {y} {FIRST_Z} {end_x} {y} {end_z} minecraft:stone");
            (fill, "Successfully filled")
        })
        .into();
    for (i, summon) in summons.into_iter().enumerate() {
        let x = FIRST_X + 1 + SPACING * i32::try_from(i % PER_ROW).unwrap_or(0);
        let z = FIRST_Z + 1 + SPACING * i32::try_from(i / PER_ROW).unwrap_or(0);
        if let Some((block, dz)) = summon.block {
            out.push((
                format!("setblock {x} {Y} {} minecraft:{block}", z + dz),
                "Changed the block",
            ));
        }
        let nbt = summon
            .nbt
            .replace("{x}", &x.to_string())
            .replace("{y}", &Y.to_string())
            .replace("{z}", &z.to_string())
            .replace("{fence}", &(z - 1).to_string());
        out.push((
            format!("summon minecraft:{} {x} {Y} {z} {{{nbt}}}", summon.id),
            "Summoned new",
        ));
    }
    out
}
