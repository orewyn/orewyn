use super::*;

fn body(id: u64, x: f64) -> Body {
    let position = [x, 0.0, 0.0];
    Body {
        id: EntityId(id),
        position,
        bounds: Aabb::of_entity(position.into(), 0.9, 1.4),
        solid: true,
        moves: true,
        carries: false,
        vehicle: None,
    }
}

fn pushed(shove: &Shove, [x, z]: [f64; 2]) {
    let off = (shove.push[0] - x).abs() + (shove.push[1] - z).abs();
    assert!(off < 1e-12, "{:?}", shove.push);
}

#[test]
fn two_that_overlap_part_twice_as_fast_as_one_pushes() {
    let shoves = shove(&[body(1, 0.0), body(2, 0.25)]);
    pushed(&shoves[0], [-0.05, 0.0]);
    pushed(&shoves[1], [0.05, 0.0]);
    assert_eq!((shoves[0].crowd, shoves[1].crowd), (1, 1));
}

#[test]
fn those_apart_do_nothing_to_each_other() {
    let shoves = shove(&[body(1, 0.0), body(2, 0.9)]);
    assert_eq!(shoves, [Shove::default(); 2]);
}

#[test]
fn those_in_one_spot_crowd_without_a_push() {
    let shoves = shove(&[body(1, 0.0), body(2, 0.0)]);
    let crowded = Shove {
        crowd: 1,
        ..Shove::default()
    };
    assert_eq!(shoves, [crowded; 2]);
}

#[test]
fn one_that_climbs_pushes_and_is_not_pushed_or_counted() {
    let climber = Body {
        solid: false,
        ..body(1, 0.0)
    };
    let shoves = shove(&[climber, body(2, 0.25)]);
    pushed(&shoves[0], [0.0; 2]);
    pushed(&shoves[1], [0.025, 0.0]);
    assert_eq!((shoves[0].crowd, shoves[1].crowd), (1, 0));
}

#[test]
fn a_rider_is_not_counted_and_does_not_push_its_vehicle() {
    let rider = Body {
        vehicle: Some(EntityId(2)),
        moves: false,
        ..body(1, 0.0)
    };
    let mount = Body {
        carries: true,
        ..body(2, 0.25)
    };
    let shoves = shove(&[rider, mount, body(3, 0.5)]);
    pushed(&shoves[1], [0.0; 2]);
    assert_eq!(shoves[2].crowd, 1, "only the vehicle counts");
}

#[test]
fn many_bodies_far_apart_are_not_compared() {
    let line: Vec<Body> = (0..100_000_u32)
        .map(|i| body(u64::from(i), f64::from(i) * 3.0))
        .collect();
    assert!(shove(&line).iter().all(|s| s.crowd == 0));
}
