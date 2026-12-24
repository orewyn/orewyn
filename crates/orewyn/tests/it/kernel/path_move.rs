//! Swimming and flying paths.
#![allow(clippy::expect_used, reason = "tests")]

use crate::kernel::path_common;

use orewyn::kernel::path::{MapWorld, Mode, PathType};
use path_common::{at, cells, path, request, walled};

/// A pool three cells deep with a pillar in the middle.
fn pool() -> MapWorld {
    let water: &[&str] = &[
        "#########",
        "#~~~#~~~#",
        "#~~~#~~~#",
        "#~~~~~~~#",
        "#########",
    ];
    let floor: &[&str] = &["#########"; 5];
    MapWorld::new(&[floor, water, water, water])
}

#[test]
fn swims_around_a_pillar_and_stays_in_the_water() {
    let found = path(&pool(), &request(Mode::Swim, at(1, 2, 1), at(7, 2, 1)));
    assert!(found.reached);
    assert!(found.nodes.iter().all(|n| n.kind == PathType::Water));
    assert!(found.nodes.iter().any(|n| n.pos.z == 3), "{found:?}");
}

#[test]
fn a_swimmer_leaves_the_water_only_if_it_breaches() {
    let mut wanted = request(Mode::Swim, at(1, 3, 1), at(3, 4, 1));
    let found = path(&pool(), &wanted);
    assert!(!found.reached);
    assert!(cells(&found).iter().all(|c| c.y <= 3));
    wanted.mover.can_breach = true;
    assert!(path(&pool(), &wanted).reached);
}

#[test]
fn flies_over_a_wall() {
    let wall = ["#######", "...#...", "...#...", "...#...", "#######"];
    let world = walled(&wall, 3);
    let mut wanted = request(Mode::Fly, at(1, 2, 2), at(5, 2, 2));
    wanted.mover.follow_range = 64.0;
    let found = path(&world, &wanted);
    assert!(found.reached);
    let over = found.nodes.iter().find(|n| n.pos.x == 3);
    assert!(over.is_some_and(|n| n.pos.y > 3), "{found:?}");
}

#[test]
fn a_flyer_has_no_floor_to_follow() {
    let found = path(
        &MapWorld::new(&[&["......"]]),
        &request(Mode::Fly, at(0, 5, 0), at(4, 8, 0)),
    );
    assert!(found.reached);
    assert_eq!(cells(&found).last(), Some(&at(4, 8, 0)));
}
