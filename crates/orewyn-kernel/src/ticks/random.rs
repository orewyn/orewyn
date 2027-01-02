//! Which blocks random ticks pick: `speed` positions in each chunk section that holds a state
//! that ticks randomly, from a seed of the world, the chunk and the tick.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::TickRandom;

/// The source of the random ticks of one chunk in one tick.
pub(super) fn source(seed: i64, chunk: ChunkPos, now: i64) -> TickRandom {
    TickRandom::new(&[
        seed.cast_unsigned(),
        i64::from(chunk.x).cast_unsigned(),
        i64::from(chunk.z).cast_unsigned(),
        now.cast_unsigned(),
    ])
}

/// The positions that random ticks pick in a chunk, lowest chunk section first. `sections`
/// counts the ticking states of each section from `min_y` up; one with none is not picked from.
pub(super) fn picks(
    chunk: ChunkPos,
    min_y: i32,
    sections: &[u16],
    speed: u32,
    random: &mut TickRandom,
) -> Vec<Pos> {
    let (x, z) = (chunk.x << 4, chunk.z << 4);
    // One allocation of the right size: a tick picks for hundreds of chunks.
    let picked = sections.iter().filter(|n| **n > 0).count();
    let mut out = Vec::with_capacity(picked * usize::try_from(speed).unwrap_or(0));
    for (bottom, _) in (min_y..).step_by(16).zip(sections).filter(|(_, n)| **n > 0) {
        for _ in 0..speed {
            let at = random.next_u64();
            let part = |shift: u32| i32::try_from((at >> shift) & 15).unwrap_or(0);
            out.push([x + part(0), bottom + part(4), z + part(8)]);
        }
    }
    out
}

/// The columns of a chunk that a weather tick picks: one chance in 48 for each random tick.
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
    use super::*;

    const CHUNK: ChunkPos = ChunkPos { x: -2, z: 3 };

    #[test]
    fn only_sections_that_hold_a_ticking_state_are_picked_from() {
        let mut random = source(1, CHUNK, 10);
        let got = picks(CHUNK, -64, &[0, 0, 0, 0, 0, 0, 0, 0, 1], 3, &mut random);
        assert_eq!(got.len(), 3);
        for [x, y, z] in got {
            assert!((-32..-16).contains(&x) && (64..80).contains(&y) && (48..64).contains(&z));
        }
        assert!(picks(CHUNK, -64, &[0; 24], 3, &mut random).is_empty());
    }

    #[test]
    fn a_seed_gives_the_same_positions_and_each_tick_other_ones() {
        let at = |now| picks(CHUNK, -64, &[1], 3, &mut source(1, CHUNK, now));
        assert_eq!(at(10), at(10));
        assert_ne!(at(10), at(11));
    }

    /// Every block of a section is picked sooner or later.
    #[test]
    fn positions_cover_the_section() {
        let mut seen = std::collections::BTreeSet::new();
        for now in 0..4000 {
            let mut random = source(1, CHUNK, now);
            seen.extend(picks(CHUNK, -64, &[1], 3, &mut random));
        }
        assert!(seen.len() > 3800, "{}", seen.len());
    }
}
