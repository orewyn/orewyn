//! The column search against the search of each point by itself.

use crate::vanilla::worldgen::math::java;
use proptest::prelude::*;

use super::column::ColumnMemory;
use super::{BiomeSource, Parameter, ParameterPoint, SearchMemory, TargetPoint};

/// Coarse values, so that entries are often equally near and the tie order matters.
fn interval() -> impl Strategy<Value = Parameter> {
    (-3_i64..=3, 0_i64..=2).prop_map(|(min, width)| Parameter {
        min,
        max: min + width,
    })
}

fn entry(depths: usize) -> impl Strategy<Value = (String, ParameterPoint)> {
    let other = prop::collection::vec(interval(), 6);
    (0..depths, other, 0..40_usize).prop_map(|(depth, other, biome)| {
        let at = 3 * i64::from(java::count(depth)) - 3;
        let space = [
            other[0],
            other[1],
            other[2],
            other[3],
            Parameter { min: at, max: at },
            other[4],
            other[5],
        ];
        (format!("biome_{biome}"), ParameterPoint { space })
    })
}

fn check(entries: &[(String, ParameterPoint)], columns: &[[i64; 6]]) -> bool {
    let source = BiomeSource::new(entries);
    assert!(source.is_ok());
    let Ok(source) = source else { return false };
    let (mut column, mut point) = (ColumnMemory::default(), SearchMemory::default());
    columns.iter().all(|&values| {
        let depths = -6_i64..=12;
        let target = TargetPoint { values }.array();
        let mut found = Vec::new();
        let searched = source.column(target, depths.clone(), &mut column, &mut found);
        searched
            && depths.zip(&found).all(|(depth, leaf)| {
                let mut values = values;
                values[4] = depth;
                source.nearest(TargetPoint { values }, &mut point) == *leaf
            })
    })
}

proptest! {
    #[test]
    fn a_column_has_the_biomes_of_its_points(
        entries in prop::collection::vec(entry(4), 1..120),
        columns in prop::collection::vec(prop::array::uniform6(-4_i64..=4), 1..8),
    ) {
        prop_assert!(check(&entries, &columns));
    }
}

#[test]
fn too_many_depth_ranges_are_left_to_the_point_search() {
    let entries: Vec<(String, ParameterPoint)> = (0..9)
        .map(|depth| {
            let mut space = [Parameter { min: 0, max: 0 }; 7];
            space[4] = Parameter {
                min: depth,
                max: depth,
            };
            ("biome".to_owned(), ParameterPoint { space })
        })
        .collect();
    let source = BiomeSource::new(&entries);
    assert!(source.is_ok());
    let Ok(source) = source else { return };
    let mut out = Vec::new();
    let memory = &mut ColumnMemory::default();
    assert!(!source.column([0; 7], 0..4, memory, &mut out));
    assert!(out.is_empty());
}

#[test]
fn the_leaf_before_wins_an_exact_tie_and_no_other() {
    let entry = |name: &str, temperature: i64| {
        let mut space = [Parameter { min: 0, max: 0 }; 7];
        space[0] = Parameter {
            min: temperature,
            max: temperature,
        };
        (name.to_owned(), ParameterPoint { space })
    };
    let entries = [entry("cold", -2), entry("warm", 3)];
    let source = BiomeSource::new(&entries);
    assert!(source.is_ok());
    let Ok(source) = source else { return };
    let at = |temperature| TargetPoint {
        values: [temperature, 0, 0, 0, 0, 0],
    };
    let hint = &mut SearchMemory::default();
    let warm = source.nearest(at(3), hint).0;
    let cold = source.nearest(at(-3), hint).0;
    assert_ne!(warm, cold);
    // Both are as near to 0 (above an interval vanilla counts one more): the search alone
    // takes the first in tree order.
    let middle = source.nearest(at(0), &mut SearchMemory::default());
    let other = if middle.0 == warm { cold } else { warm };
    assert_eq!(source.prefer(None, middle, at(0)), middle.0);
    assert_eq!(source.prefer(Some(other), middle, at(0)), other);
    // A leaf that is farther than the nearest one never wins.
    let near_cold = source.nearest(at(-3), hint);
    assert_eq!(source.prefer(Some(warm), near_cold, at(-3)), cold);
}
