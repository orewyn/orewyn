use crate::world::Vec3;
use alloc::string::ToString as _;

use super::*;

/// A box of one block by one block around a point, as a player's.
fn area(x: f64, z: f64) -> Bounds {
    Bounds {
        min_x: x - 0.3,
        min_z: z - 0.3,
        max_x: x + 0.3,
        max_z: z + 0.3,
    }
}

fn small() -> Border {
    let mut border = Border::default();
    border.set_size(20.0);
    border
}

#[test]
fn the_edges_are_half_the_size_from_the_centre() {
    let bounds = small().bounds();
    assert!(bounds.contains(-10.0, -10.0, 0.0));
    assert!(!bounds.contains(10.0, 0.0, 0.0));
    assert!(bounds.contains(10.0, 0.0, 0.5));
    assert!(bounds.contains_box(-10.0, -10.0, 10.0, 10.0));
    assert!(!bounds.contains_box(-10.0, -10.0, 10.1, 10.0));
    // The chunk from 0 to 15 has its corner at 15, outside.
    assert!(!bounds.contains_chunk(0, 0));
    let mut wide = small();
    wide.set_size(40.0);
    assert!(wide.bounds().contains_chunk(0, 0));
    let Vec3 { x, z, .. } = bounds.clamp(50.0, -50.0);
    assert!(bounds.contains(x, z, 0.0));
}

#[test]
fn harm_starts_past_the_safe_zone_and_grows_with_distance() {
    let mut border = small();
    let at = |border: &Border, x: f64| border.damage(Vec3::new(x, 0.0, 0.0), area(x, 0.0));
    assert_eq!(at(&border, 9.0), None);
    assert_eq!(at(&border, 14.9), None, "safe zone");
    assert_eq!(at(&border, 16.0), Some(1.0), "at least 1");
    assert_eq!(at(&border, 45.0), Some(6.0));
    border.damage_per_block = 0.0;
    assert_eq!(at(&border, 45.0), None);
}

#[test]
fn a_saved_border_goes_on_moving() {
    let mut border = Border::default();
    border.lerp_size(100.0, 10.0, 90);
    for _ in 0..30 {
        border.tick();
    }
    let saved = border.settings();
    assert_eq!((saved.size, saved.lerp_time), (70.0, 60));
    let mut back = Border::from_settings(&saved).unwrap();
    for _ in 0..60 {
        border.tick();
        back.tick();
        assert!((back.size() - border.size()).abs() < 1e-9);
    }
    assert_eq!(back.status(), Status::Stationary);
    assert!((back.size() - 10.0).abs() < f64::EPSILON);
}

#[test]
fn a_centre_out_of_range_is_refused() {
    let mut saved = Border::default().settings();
    saved.center_x = 3.0e7;
    let error = Border::from_settings(&saved).unwrap_err();
    assert!(error.to_string().contains("out of range"));
}

#[test]
fn a_change_of_no_ticks_ends_at_the_target() {
    let mut border = Border::default();
    border.lerp_size(100.0, 10.0, 0);
    border.tick();
    assert!((border.size() - 10.0).abs() < f64::EPSILON);
    assert_eq!(border.status(), Status::Stationary);
}
