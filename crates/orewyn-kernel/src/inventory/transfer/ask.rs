//! Asks the providers of the blocks what they do with an item.

use orewyn_shared::world::behaviour::{Dispensed, Held, Used};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use crate::kernel::chunks::WorldChunks;

/// Keeps the random source of a dispensed item apart from those of ticks.
const USE: u64 = 0xD15F;

/// What the providers of `chunks` do with an item: the changes that they ask for, and what it
/// costs.
pub(super) fn ask(chunks: &WorldChunks, used: &Dispensed<'_>) -> Option<(Reaction, Held)> {
    let [x, y, z] = used.from.map(|v| i64::from(v).cast_unsigned());
    let seed = chunks.seed().cast_unsigned();
    let mut random = TickRandom::new(&[seed, USE, chunks.now().cast_unsigned(), x, y, z]);
    let providers = chunks.providers.blocks.iter();
    let answer = providers
        .map(|p| p.dispense(chunks, used, &mut random))
        .find(|used| !matches!(used, Used::NotMine))?;
    match answer {
        Used::Done { reaction, held } => Some((reaction, held)),
        Used::NotMine | Used::Refused => None,
    }
}
