use super::*;

const O: Vec3 = Vec3::new(0.0, 0.0, 0.0);

fn near(a: Vec3, b: Vec3) -> bool {
    a.distance(b) < 1e-9
}

#[test]
fn circle_points_lie_on_the_circle() {
    let c = circle(O, 3.0, 12).unwrap();
    assert!(c.iter().all(|p| (p.distance(O) - 3.0).abs() < 1e-9));
    assert!(near(c[0], Vec3::new(3.0, 0.0, 0.0)));
}

#[test]
fn helix_ends_at_the_top() {
    let h = helix(O, 1.0, 4.0, 2.0, 9).unwrap();
    assert!(near(h[0], Vec3::new(1.0, 0.0, 0.0)));
    assert!(near(h[8], Vec3::new(1.0, 4.0, 0.0)));
}

#[test]
fn line_includes_both_ends_and_keeps_spacing() {
    let to = Vec3::new(3.0, 0.0, 4.0);
    let l = line(O, to, 0.5).unwrap();
    assert_eq!(l.len(), 11);
    assert!(near(l[10], to));
    assert!(l.windows(2).all(|w| w[0].distance(w[1]) <= 0.5 + 1e-9));
}

#[test]
fn a_bad_spacing_is_an_error() {
    let to = Vec3::new(1.0, 0.0, 0.0);
    assert!(line(O, to, 0.0).is_err());
    assert!(line(O, to, f64::NAN).is_err());
    assert!(line(O, Vec3::new(1.0e9, 0.0, 0.0), 0.001).is_err());
}

#[test]
fn sphere_points_lie_on_the_sphere() {
    let s = sphere(O, 2.0, 100).unwrap();
    assert!(s.iter().all(|p| (p.distance(O) - 2.0).abs() < 1e-9));
    assert!(s[0].y < -1.9 && s[99].y > 1.9);
}

#[test]
fn polygon_starts_on_a_corner() {
    let p = polygon(O, 1.0, 4, 5).unwrap();
    assert_eq!(p.len(), 20);
    assert!(near(p[5], Vec3::new(0.0, 0.0, 1.0)));
}

#[test]
fn too_many_points_fail() {
    assert_eq!(
        circle(O, 1.0, MAX_POINTS + 1),
        Err(TooMany {
            points: MAX_POINTS + 1
        })
    );
    assert!(polygon(O, 1.0, usize::MAX, 2).is_err());
}

#[test]
fn rotate_turns_about_the_pivot() {
    let pivot = Vec3::new(10.0, 0.0, 10.0);
    let mut pts = [Vec3::new(10.0, 1.0, 11.0)];
    rotate(&mut pts, pivot, 90.0);
    assert!(near(pts[0], Vec3::new(9.0, 1.0, 10.0)));
}
