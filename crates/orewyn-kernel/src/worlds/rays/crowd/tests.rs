use super::*;

fn target(uuid: u128, x: f64) -> Target {
    Target {
        uuid,
        kind: "zombie",
        owner: None,
        player: None,
        body: Aabb::of_entity([x, 0.0, 0.0].into(), 0.6, 2.0),
    }
}

fn crowd(targets: Vec<Target>) -> Crowd {
    let mut crowd = Crowd::default();
    for target in targets {
        let id = EntityId(u64::try_from(target.uuid).unwrap_or(0));
        crowd.insert(id, target);
    }
    crowd
}

fn first(crowd: &Crowd, from: f64, to: f64, what: &Entities) -> Option<u128> {
    let ray = Ray::new([from, 1.0, 0.0], [to, 1.0, 0.0]);
    match crowd.first(&ray, what, ("", ""))? {
        (_, RayHit::Entity(hit)) => Some(hit.uuid),
        (_, RayHit::Block(_)) => None,
    }
}

#[test]
fn the_nearest_box_on_the_way_is_hit_in_either_direction() {
    let crowd = crowd(vec![target(3, 30.0), target(1, 10.0), target(2, 20.0)]);
    let all = Entities::default();
    assert_eq!(first(&crowd, 0.0, 40.0, &all), Some(1));
    assert_eq!(first(&crowd, 40.0, 0.0, &all), Some(3));
    assert_eq!(first(&crowd, 0.0, 9.0, &all), None);
    // Inside a box, that box is hit at once.
    assert_eq!(first(&crowd, 20.0, 40.0, &all), Some(2));
}

#[test]
fn a_box_that_is_taken_away_is_not_hit() {
    let mut crowd = crowd(vec![target(1, 10.0), target(2, 20.0)]);
    crowd.remove(EntityId(1), target(1, 10.0).body.min.x);
    assert_eq!(first(&crowd, 0.0, 40.0, &Entities::default()), Some(2));
    crowd.remove(EntityId(2), target(2, 20.0).body.min.x);
    assert_eq!(crowd, Crowd::default());
}

#[test]
fn a_skipped_box_is_passed_and_a_margin_reaches_further() {
    let crowd = crowd(vec![target(1, 10.0), target(2, 20.0)]);
    let skip = Entities {
        skip: vec![1],
        ..Entities::default()
    };
    assert_eq!(first(&crowd, 0.0, 40.0, &skip), Some(2));
    let wide = Entities {
        margin: 1.0,
        ..Entities::default()
    };
    assert_eq!(first(&crowd, 0.0, 9.0, &wide), Some(1));
}
