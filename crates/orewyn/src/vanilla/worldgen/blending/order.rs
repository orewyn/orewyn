//! The order in which vanilla walks its map of old chunks, a fastutil
//! `Long2ObjectOpenHashMap`. Ties between equally near old biomes go to the first one, so
//! new terrain matches only with the same order.

use crate::vanilla::worldgen::math::java;

/// The indices of the chunk positions `keys`, put in this order, as the map iterates them.
pub(super) fn iteration_order(keys: &[(i32, i32)]) -> Vec<usize> {
    let mut table: Vec<Option<(u64, usize)>> = vec![None; 32];
    let mut zero = None;
    // The map's size is the number of keys before this one.
    for (index, &(x, z)) in keys.iter().enumerate() {
        let key = pack(x, z);
        if key == 0 {
            zero = Some(index);
        } else {
            insert(&mut table, key, index);
        }
        // `if (size++ >= maxFill) rehash`, with a load factor of 0.75.
        if index >= table.len() * 3 / 4 {
            let mut grown = vec![None; table.len() * 2];
            for &(key, index) in table.iter().rev().flatten() {
                insert(&mut grown, key, index);
            }
            table = grown;
        }
    }
    let slots = table.iter().rev().flatten().map(|(_, index)| *index);
    zero.into_iter().chain(slots).collect()
}

/// `ChunkPos.pack`.
fn pack(x: i32, z: i32) -> u64 {
    u64::from(x.cast_unsigned()) | (u64::from(z.cast_unsigned()) << 32)
}

/// Linear probing from `HashCommon.mix(key)`.
fn insert(table: &mut [Option<(u64, usize)>], key: u64, index: usize) {
    let mut mixed = key.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    mixed ^= mixed >> 32;
    mixed ^= mixed >> 16;
    let mask = table.len() - 1;
    let mut slot = java::wide_index(mixed) & mask;
    while table[slot].is_some() {
        slot = (slot + 1) & mask;
    }
    table[slot] = Some((key, index));
}
