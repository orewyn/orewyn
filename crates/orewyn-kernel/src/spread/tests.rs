use std::collections::BTreeSet;

use super::{candidates, column};

#[test]
fn a_search_tries_each_column_of_the_square_once() {
    for radius in [1, 2, 10] {
        let count = candidates(radius);
        let side = radius * 2 + 1;
        assert_eq!(count, side * side);
        let tried: BTreeSet<_> = (0..count).map(|i| column(radius, 7 % count, i)).collect();
        assert_eq!(tried.len(), usize::try_from(count).unwrap_or_default());
        let reach = i32::try_from(radius).unwrap_or_default();
        assert!(
            tried
                .iter()
                .all(|(x, z)| x.abs() <= reach && z.abs() <= reach)
        );
    }
}

#[test]
fn a_huge_radius_tries_no_more_than_vanilla() {
    assert_eq!(candidates(u32::MAX), 1024);
    assert_eq!(candidates(16), 1024);
}
