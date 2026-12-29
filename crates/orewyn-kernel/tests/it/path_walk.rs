//! Walking and climbing paths. The expected paths follow from vanilla's walking and search rules.

use crate::path_common;

use orewyn_kernel::path::{MapWorld, Mode, PathType};
use path_common::{at, cells, path, request, walled};

const OPEN_ROOM: [&str; 5] = [".......", ".......", ".......", ".......", "......."];

#[test]
fn walks_straight_over_open_ground() {
    let world = walled(&OPEN_ROOM, 1);
    let found = path(&world, &request(Mode::Walk, at(1, 1, 2), at(5, 1, 2)));
    let straight: Vec<_> = (1..=5).map(|x| at(x, 1, 2)).collect();
    assert_eq!(cells(&found), straight);
    assert!(found.reached);
    assert!(found.climb_to.is_none());
}

#[test]
fn walks_around_a_wall() {
    let wall = ["...#...", "...#...", "...#...", "...#...", "......."];
    let world = walled(&wall, 2);
    let found = path(&world, &request(Mode::Walk, at(1, 1, 1), at(5, 1, 1)));
    let cells = cells(&found);
    assert!(found.reached);
    assert_eq!(cells.last(), Some(&at(5, 1, 1)));
    assert!(cells.contains(&at(3, 1, 4)), "through the gap: {cells:?}");
    assert!(cells.iter().all(|c| c.y == 1 && (c.x != 3 || c.z == 4)));
}

#[test]
fn keeps_clear_of_lava() {
    let floor: [&str; 7] = [
        "###L###", "###L###", "#######", "#######", "#######", "#######", "#######",
    ];
    let world = MapWorld::new(&[&floor]);
    let found = path(&world, &request(Mode::Walk, at(1, 1, 0), at(5, 1, 0)));
    assert!(found.reached);
    for node in &found.nodes {
        let near_lava = (node.pos.x - 3).abs() <= 1 && node.pos.z <= 2;
        assert!(!near_lava, "{node:?}");
        assert_ne!(node.kind, PathType::FireInNeighbor);
    }
}

#[test]
fn stops_before_lava_that_spans_the_way() {
    let floor = ["###L###", "###L###", "###L###"];
    let world = MapWorld::new(&[&floor]);
    let found = path(&world, &request(Mode::Walk, at(0, 1, 1), at(6, 1, 1)));
    assert!(!found.reached);
    assert!(cells(&found).iter().all(|c| c.x < 3), "{found:?}");
}

#[test]
fn an_unreachable_target_gives_the_path_to_the_closest_node() {
    let wall = [
        "....#....",
        "....#....",
        "....#....",
        "....#....",
        "....#....",
    ];
    let world = walled(&wall, 3);
    let found = path(&world, &request(Mode::Walk, at(1, 1, 2), at(7, 1, 2)));
    assert!(!found.reached);
    assert_eq!(cells(&found), [at(1, 1, 2), at(2, 1, 2), at(3, 1, 2)]);
    assert!((found.distance - 4.0).abs() < f32::EPSILON);
}

#[test]
fn the_follow_range_cuts_a_long_path() {
    let row = ".".repeat(31);
    let world = walled(&[row.as_str()], 1);
    let mut wanted = request(Mode::Walk, at(0, 1, 0), at(30, 1, 0));
    let found = path(&world, &wanted);
    assert!(!found.reached);
    // A node is taken only while the walked length is below 16.
    assert_eq!(cells(&found).last(), Some(&at(15, 1, 0)));
    wanted.mover.follow_range = 40.0;
    assert!(path(&world, &wanted).reached);
}

#[test]
fn climbs_one_block_at_a_time() {
    let world = MapWorld::new(&[&["########"], &["..######"], &["....####"], &["......##"]]);
    let found = path(&world, &request(Mode::Walk, at(0, 1, 0), at(7, 4, 0)));
    assert!(found.reached);
    let heights: Vec<_> = cells(&found).iter().map(|c| c.y).collect();
    assert_eq!(heights, [1, 1, 2, 2, 3, 3, 4, 4]);
}

#[test]
fn a_climber_heads_up_a_wall_that_stops_a_walker() {
    let wall = ["...#..."];
    let mut layers: Vec<&[&str]> = vec![&["#######"]];
    layers.extend([&wall[..]; 3]);
    let world = MapWorld::new(&layers);
    let target = at(3, 4, 0);
    let walker = path(&world, &request(Mode::Walk, at(0, 1, 0), target));
    let spider = path(&world, &request(Mode::Climb, at(0, 1, 0), target));
    assert!(!walker.reached);
    assert_eq!(cells(&spider), cells(&walker));
    assert_eq!(cells(&spider).last(), Some(&at(2, 1, 0)));
    assert_eq!(spider.climb_to, Some(target));
}

#[test]
fn drops_three_blocks_but_not_four() {
    let ledge = |height: usize| {
        let mut layers: Vec<&[&str]> = vec![&["######"]];
        layers.extend(std::iter::repeat_n(&["##...."][..], height));
        MapWorld::new(&layers)
    };
    for (drop, down) in [(3, true), (4, false)] {
        let top = i32::try_from(drop).expect("small") + 1;
        let wanted = request(Mode::Walk, at(0, top, 0), at(5, 1, 0));
        assert_eq!(path(&ledge(drop), &wanted).reached, down, "drop {drop}");
    }
}

#[test]
fn opens_a_wooden_door_only_when_able() {
    let world = walled(&["...#...", "...D...", "...#..."], 2);
    let mut wanted = request(Mode::Walk, at(1, 1, 1), at(5, 1, 1));
    assert!(!path(&world, &wanted).reached);
    wanted.mover.can_open_doors = true;
    let found = path(&world, &wanted);
    assert!(found.reached);
    let door = found.nodes.iter().find(|n| n.pos == at(3, 1, 1));
    assert_eq!(door.map(|n| n.kind), Some(PathType::WalkableDoor));
}

#[test]
fn a_fence_is_not_jumped_but_a_slab_is_stepped_on() {
    let fence = MapWorld::new(&[&["#####"], &["..F.."]]);
    let slab = MapWorld::new(&[&["#####"], &["..._."]]);
    let wanted = request(Mode::Walk, at(0, 1, 0), at(4, 1, 0));
    assert!(!path(&fence, &wanted).reached);
    assert!(path(&slab, &wanted).reached);
}

#[test]
fn a_mob_in_the_air_gets_no_walking_path() {
    let world = walled(&OPEN_ROOM, 1);
    let mut wanted = request(Mode::Walk, at(1, 1, 2), at(5, 1, 2));
    wanted.mover.on_ground = false;
    let mut scratch = orewyn_kernel::path::Scratch::default();
    assert!(orewyn_kernel::path::find_path(&world, &wanted, &mut scratch).is_none());
}

#[test]
fn a_walker_on_lava_goes_around_a_wall_in_a_lake() {
    // Two deep, so that only the surface leads across.
    let floor = [".......", ".......", "......."];
    let lake = ["LLLLLLL", "LLLLLLL", "LLLLLLL"];
    let surface = ["LLL#LLL", "LLL#LLL", "LLLLLLL"];
    let air = [".......", ".......", "......."];
    let world = MapWorld::new(&[&floor, &lake, &surface, &air, &air]);
    let mut wanted = request(Mode::Walk, at(1, 1, 0), at(5, 2, 0));
    wanted.mover.on_ground = false;
    wanted.mover.can_walk_on_lava = true;
    wanted.mover.malus.set(PathType::Lava, 0.0);
    let found = path(&world, &wanted);
    assert!(found.reached, "{found:?}");
    let cells = cells(&found);
    assert_eq!(cells.first(), Some(&at(1, 2, 0)), "from the surface");
    assert!(cells.contains(&at(3, 2, 2)), "through the gap: {cells:?}");
    assert!(cells.iter().all(|c| c.y == 2), "{cells:?}");
}
