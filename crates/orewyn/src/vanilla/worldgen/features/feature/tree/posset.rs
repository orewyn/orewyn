//! A `HashSet<BlockPos>` that iterates in the order of Java's `HashSet` ([`java_set_order`]).
//!
//! The tree feature hands its sets to the decorators as lists sorted by Y, and `List.sort` is
//! stable, so blocks of one Y keep the order in which the Java `HashSet` iterated them. The
//! decorators draw random numbers along that order.

use std::collections::BTreeSet;

use crate::vanilla::worldgen::features::java_set::java_set_order;
use crate::vanilla::worldgen::features::pos::Pos;

/// Positions in insertion order, with the iteration order of a Java `HashSet`.
#[derive(Default)]
pub struct PosSet {
    order: Vec<Pos>,
    seen: BTreeSet<Pos>,
}

impl PosSet {
    /// `add`.
    pub fn insert(&mut self, p: Pos) {
        if self.seen.insert(p) {
            self.order.push(p);
        }
    }

    /// `contains`.
    #[must_use]
    pub fn contains(&self, p: Pos) -> bool {
        self.seen.contains(&p)
    }

    /// Whether the set is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// The positions in the order that iterating a Java `HashSet` gives.
    #[must_use]
    pub fn java_order(&self) -> Vec<Pos> {
        java_set_order(&self.order)
    }

    /// Like `java_order`, then sorted by Y with a stable sort, as `TreeDecorator.Context` does.
    #[must_use]
    pub fn sorted_by_y(&self) -> Vec<Pos> {
        let mut v = self.java_order();
        v.sort_by_key(|p| p[1]);
        v
    }

    /// The positions in insertion order.
    #[must_use]
    pub fn insertion_order(&self) -> &[Pos] {
        &self.order
    }
}

#[cfg(test)]
mod tests {
    use super::PosSet;

    /// Positions in insertion order, and the order that Java 25 iterates a `HashSet` of
    /// `BlockPos`-hashed records holding them (recorded with a small Java program).
    const INSERTED: [[i32; 3]; 60] = [
        [-292, 64, 508],
        [-295, 64, 508],
        [-296, 65, 508],
        [-297, 69, 503],
        [-293, 64, 502],
        [-299, 62, 507],
        [-298, 69, 503],
        [-292, 68, 505],
        [-299, 70, 505],
        [-294, 69, 502],
        [-293, 66, 501],
        [-296, 65, 508],
        [-296, 69, 501],
        [-299, 72, 502],
        [-300, 65, 506],
        [-295, 66, 504],
        [-298, 67, 501],
        [-298, 68, 502],
        [-295, 60, 502],
        [-293, 65, 505],
        [-295, 67, 503],
        [-298, 60, 500],
        [-294, 65, 502],
        [-294, 67, 501],
        [-296, 62, 507],
        [-293, 69, 501],
        [-297, 71, 501],
        [-296, 66, 507],
        [-297, 67, 503],
        [-297, 71, 504],
        [-299, 71, 500],
        [-294, 72, 504],
        [-293, 61, 506],
        [-295, 63, 504],
        [-293, 68, 507],
        [-299, 71, 505],
        [-296, 71, 501],
        [-292, 73, 503],
        [-297, 64, 505],
        [-293, 73, 501],
        [-293, 62, 501],
        [-298, 62, 500],
        [-298, 67, 500],
        [-299, 72, 507],
        [-294, 61, 505],
        [-295, 62, 508],
        [-297, 70, 504],
        [-298, 63, 504],
        [-298, 68, 507],
        [-296, 68, 508],
        [-300, 63, 504],
        [-296, 67, 504],
        [-292, 68, 501],
        [-298, 69, 501],
        [-300, 60, 506],
        [-300, 68, 500],
        [-299, 71, 508],
        [-300, 69, 501],
        [-299, 67, 505],
        [-299, 64, 500],
    ];

    #[test]
    fn iterates_like_a_java_hash_set() {
        let mut set = PosSet::default();
        for p in INSERTED {
            set.insert(p);
        }
        let want: Vec<[i32; 3]> = vec![
            [-300, 68, 500],
            [-299, 72, 502],
            [-293, 66, 501],
            [-298, 60, 500],
            [-294, 72, 504],
            [-299, 64, 500],
            [-299, 70, 505],
            [-298, 68, 502],
            [-295, 64, 508],
            [-296, 62, 507],
            [-295, 60, 502],
            [-299, 62, 507],
            [-293, 62, 501],
            [-300, 60, 506],
            [-293, 64, 502],
            [-296, 66, 507],
            [-296, 68, 508],
            [-292, 64, 508],
            [-299, 71, 505],
            [-296, 71, 501],
            [-297, 71, 501],
            [-294, 65, 502],
            [-300, 65, 506],
            [-295, 67, 503],
            [-294, 67, 501],
            [-294, 69, 502],
            [-297, 67, 503],
            [-299, 67, 505],
            [-298, 67, 501],
            [-296, 65, 508],
            [-293, 61, 506],
            [-295, 66, 504],
            [-298, 68, 507],
            [-292, 68, 501],
            [-298, 62, 500],
            [-297, 70, 504],
            [-299, 72, 507],
            [-295, 62, 508],
            [-293, 68, 507],
            [-292, 68, 505],
            [-297, 64, 505],
            [-293, 73, 501],
            [-298, 67, 500],
            [-298, 69, 501],
            [-300, 69, 501],
            [-299, 71, 500],
            [-298, 63, 504],
            [-300, 63, 504],
            [-296, 67, 504],
            [-293, 69, 501],
            [-292, 73, 503],
            [-299, 71, 508],
            [-297, 69, 503],
            [-298, 69, 503],
            [-296, 69, 501],
            [-297, 71, 504],
            [-294, 61, 505],
            [-293, 65, 505],
            [-295, 63, 504],
        ];
        assert_eq!(set.java_order(), want);
    }
}
