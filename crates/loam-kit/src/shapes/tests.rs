use super::*;
use proptest::prelude::*;

const O: BlockPos = BlockPos::new(0, 0, 0);

#[test]
fn a_unit_sphere_is_a_cross() {
    let s = sphere(O, 1.0, Fill::Solid).unwrap_or_default();
    assert_eq!(s.len(), 7);
    assert_eq!(s[0], BlockPos::new(0, -1, 0));
}

#[test]
fn a_hollow_sphere_has_no_inner_blocks() {
    let s = sphere(O, 3.0, Fill::Hollow).unwrap_or_default();
    assert!(!s.contains(&O));
    assert!(s.contains(&BlockPos::new(3, 0, 0)));
}

#[test]
fn edges_of_a_cube() {
    let e = edges(O, BlockPos::new(2, 2, 2)).unwrap_or_default();
    // 8 corners and one middle block on each of 12 edges.
    assert_eq!(e.len(), 20);
}

#[test]
fn walls_have_no_floor() {
    let w = walls(O, BlockPos::new(2, 1, 2)).unwrap_or_default();
    assert_eq!(w.len(), 16);
    assert!(!w.contains(&BlockPos::new(1, 0, 1)));
}

#[test]
fn a_cylinder_of_height_zero_is_empty() {
    assert_eq!(cylinder(O, 3.0, 0, Fill::Solid), Ok(Vec::new()));
}

#[test]
fn a_circle_is_one_block_thick() {
    let c = circle(O, 2.0).unwrap_or_default();
    assert!(c.iter().all(|p| p.y == 0));
    assert!(!c.contains(&O));
}

#[test]
fn a_huge_sphere_fails_fast() {
    assert!(sphere(O, 1.0e9, Fill::Hollow).is_err());
    assert!(line(O, BlockPos::new(i32::MAX, 0, 0)).is_err());
}

#[test]
fn a_negative_radius_is_empty() {
    assert_eq!(sphere(O, -1.0, Fill::Solid), Ok(Vec::new()));
    assert_eq!(sphere(O, f64::NAN, Fill::Solid), Ok(Vec::new()));
}

#[test]
fn a_diagonal_line() {
    let l = line(O, BlockPos::new(4, 2, 0)).unwrap_or_default();
    assert_eq!(l.len(), 5);
    assert_eq!(l[2], BlockPos::new(2, 1, 0));
}

proptest! {
    #[test]
    fn a_line_ends_at_both_points(a in -50i32..50, b in -50i32..50, c in -50i32..50) {
        let end = BlockPos::new(a, b, c);
        let l = line(O, end).unwrap_or_default();
        prop_assert_eq!(l.first(), Some(&O));
        prop_assert_eq!(l.last(), Some(&end));
        for w in l.windows(2) {
            prop_assert!((w[0].x - w[1].x).abs() <= 1);
            prop_assert!((w[0].y - w[1].y).abs() <= 1);
            prop_assert!((w[0].z - w[1].z).abs() <= 1);
        }
    }

    #[test]
    fn shapes_come_sorted(r in 0.0f64..6.0) {
        let s = sphere(O, r, Fill::Hollow).unwrap_or_default();
        let key = |p: &BlockPos| (p.y, p.z, p.x);
        prop_assert!(s.windows(2).all(|w| key(&w[0]) < key(&w[1])));
    }
}
