//! The positions of the `cuboid` modifier.

/// Every position of a box of `size` from `origin` (x, then y, then z), leaving out the edges
/// or the inside when asked.
pub(super) fn emit(
    origin: [i32; 3],
    size: [i32; 3],
    edges: bool,
    interior: bool,
    out: &mut Vec<[i32; 3]>,
) {
    for x in 0..size[0] {
        for y in 0..size[1] {
            for z in 0..size[2] {
                let faces = [x, y, z]
                    .iter()
                    .zip(size)
                    .filter(|&(&at, len)| at == 0 || at == len - 1)
                    .count();
                if (edges || faces < 2) && (interior || faces > 0) {
                    out.push([origin[0] + x, origin[1] + y, origin[2] + z]);
                }
            }
        }
    }
}
