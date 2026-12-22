//! The iteration order of a Java `HashSet<BlockPos>`, which decides the order of random draws.

/// `positions` (distinct, in insertion order) in the order a `HashSet` iterates them.
// ponytail: buckets of 8 or more in a table of 64 or more become trees in Java, which changes
// their order. Column positions do not collide that much. Upgrade path: model the tree bins.
pub(super) fn java_set_order(mut positions: Vec<[i32; 3]>) -> Vec<[i32; 3]> {
    let mut capacity: usize = 16;
    while positions.len() > capacity / 4 * 3 {
        capacity *= 2;
    }
    // Resizing keeps the order within a bucket, so a stable sort by the final bucket is exact.
    positions.sort_by_key(|&[x, y, z]| {
        let hash = y
            .wrapping_add(z.wrapping_mul(31))
            .wrapping_mul(31)
            .wrapping_add(x) as u32;
        (hash ^ (hash >> 16)) as usize & (capacity - 1)
    });
    positions
}
