//! Which blocks random ticks pick: `speed` positions in each chunk section that holds a state
//! that ticks randomly, from a seed of the world, the chunk and the tick.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::TickRandom;
use orewyn_shared::world::{Chunk, ChunkPos};

/// The source of the random ticks of one chunk in one tick.
pub(super) fn source(seed: i64, chunk: ChunkPos, now: i64) -> TickRandom {
    TickRandom::new(&[
        seed.cast_unsigned(),
        i64::from(chunk.x).cast_unsigned(),
        i64::from(chunk.z).cast_unsigned(),
        now.cast_unsigned(),
    ])
}

/// The positions that random ticks pick in a chunk, lowest chunk section first. A section
/// whose palette holds a ticking state is picked from.
pub(super) fn picks(
    chunk: &Chunk,
    speed: u32,
    randomly: &[bool],
    random: &mut TickRandom,
) -> Vec<Pos> {
    let ticks = |s: u32| randomly.get(s as usize).copied().unwrap_or(false);
    let (x, z) = (chunk.pos.x << 4, chunk.pos.z << 4);
    let mut out = Vec::new();
    for (bottom, section) in (chunk.dimension.min_y..).step_by(16).zip(&chunk.sections) {
        // A false yes costs picks that find nothing to tick.
        if !section.blocks.may_hold(ticks) {
            continue;
        }
        for _ in 0..speed {
            let at = random.next_u64();
            let part = |shift: u32| i32::try_from((at >> shift) & 15).unwrap_or(0);
            out.push([x + part(0), bottom + part(4), z + part(8)]);
        }
    }
    out
}

/// The columns of a chunk that a weather tick picks: one chance in 48 for each
/// random tick (`ServerLevel.tickChunk`).
pub(super) fn columns(chunk: ChunkPos, speed: u32, random: &mut TickRandom) -> Vec<(i32, i32)> {
    let (x, z) = (chunk.x << 4, chunk.z << 4);
    let mut out = Vec::new();
    for _ in 0..speed {
        if random.next_below(48) != 0 {
            continue;
        }
        let at = random.next_u64();
        let part = |shift: u32| i32::try_from((at >> shift) & 15).unwrap_or(0);
        out.push((x + part(0), z + part(8)));
    }
    out
}

#[cfg(test)]
mod tests {
    use orewyn_shared::world::{Dimension, Formats, Strategy};

    use super::*;

    fn chunk() -> Chunk {
        let dimension = Dimension {
            min_y: -64,
            height: 384,
            sky_light: true,
        };
        let formats = Formats {
            blocks: Strategy::Blocks { global_bits: 15 },
            biomes: Strategy::Biomes { global_bits: 7 },
        };
        let mut c = Chunk::empty(ChunkPos { x: -2, z: 3 }, dimension, formats, 0, 0);
        c.set_block(-32, 70, 48, 5);
        c
    }

    #[test]
    fn only_sections_that_hold_a_ticking_state_are_picked_from() {
        let randomly = [false, false, false, false, false, true];
        let c = chunk();
        let mut random = source(1, c.pos, 10);
        let got = picks(&c, 3, &randomly, &mut random);
        assert_eq!(got.len(), 3);
        for [x, y, z] in got {
            assert!((-32..-16).contains(&x) && (64..80).contains(&y) && (48..64).contains(&z));
        }
        assert!(picks(&c, 3, &[], &mut random).is_empty());
    }

    #[test]
    fn a_seed_gives_the_same_positions_and_each_tick_other_ones() {
        let randomly = [true];
        let c = chunk();
        let at = |now| picks(&c, 3, &randomly, &mut source(1, c.pos, now));
        assert_eq!(at(10), at(10));
        assert_ne!(at(10), at(11));
    }

    /// Every block of a section is picked sooner or later.
    #[test]
    fn positions_cover_the_section() {
        let c = chunk();
        let mut seen = std::collections::BTreeSet::new();
        for now in 0..4000 {
            let mut random = source(1, c.pos, now);
            let got = picks(&c, 3, &[true], &mut random);
            seen.extend(got.into_iter().filter(|p| (64..80).contains(&p[1])));
        }
        assert!(seen.len() > 3800, "{}", seen.len());
    }
}
