//! `BlockPos` iteration orders that features draw and place in.

/// `distManhattan`.
#[must_use]
pub fn manhattan(a: [i32; 3], b: [i32; 3]) -> i32 {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs()
}

/// `BlockPos.withinBoxByManhattanDistance(origin, reach)`: nearest first; at equal distance by x,
/// then y, and each positive z offset before its mirror.
pub fn within_box_by_manhattan(
    origin: [i32; 3],
    [rx, ry, rz]: [i32; 3],
) -> impl Iterator<Item = [i32; 3]> {
    (0..=rx + ry + rz).flat_map(move |depth| {
        let max_x = rx.min(depth);
        (-max_x..=max_x).flat_map(move |x| {
            let max_y = ry.min(depth - x.abs());
            (-max_y..=max_y).flat_map(move |y| {
                let z = depth - x.abs() - y.abs();
                let at = move |dz: i32| [origin[0] + x, origin[1] + y, origin[2] + dz];
                let near = (z <= rz).then(|| at(z));
                let mirror = (z <= rz && z != 0).then(|| at(-z));
                near.into_iter().chain(mirror)
            })
        })
    })
}

/// `BlockPos.betweenClosed` over the square of radius `reach` around `origin`, at its Y: x runs
/// fastest, then z.
pub fn square(origin: [i32; 3], reach: i32) -> impl Iterator<Item = [i32; 3]> {
    (-reach..=reach).flat_map(move |dz| {
        (-reach..=reach).map(move |dx| [origin[0] + dx, origin[1], origin[2] + dz])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The order of `BlockPos.withinBoxByManhattanDistance(ZERO, 1, 0, 1)`.
    #[test]
    fn manhattan_box_goes_out_from_the_middle() {
        let got: Vec<_> = within_box_by_manhattan([0, 0, 0], [1, 0, 1])
            .map(|p| (p[0], p[2]))
            .collect();
        let want = [
            (0, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 0),
            (-1, 1),
            (-1, -1),
            (1, 1),
            (1, -1),
        ];
        assert_eq!(got, want);
    }
}
