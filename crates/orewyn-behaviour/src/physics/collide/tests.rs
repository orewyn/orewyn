use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};

use crate::vanilla::physics::VanillaPhysics;

/// State 0 is air, 1 a full block, 2 a bottom slab.
const REPORT: &str =
    r#"{"shapes":[[],[[0,0,0,1,1,1]],[[0,0,0,1,0.5,1]]],"states":[0,1,2],"factors":{}}"#;

/// A floor at y = -1 and one block of the given state at (2, 0, 0).
struct Floor(u32);

impl BlockReader for Floor {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        match (x, y, z) {
            (_, -1, _) => Some(1),
            (2, 0, 0) => Some(self.0),
            _ => Some(0),
        }
    }
}

fn physics() -> VanillaPhysics {
    let blocks =
        BlockRegistry::from_report(r#"{"minecraft:air":{"states":[{"id":0,"default":true}]}}"#)
            .unwrap();
    VanillaPhysics::from_report(REPORT, &blocks).unwrap()
}

#[test]
fn a_wall_stops_a_box_and_a_slab_is_stepped_up() {
    let p = physics();
    let body = Aabb::of_entity([0.5, 0.0, 0.5].into(), 0.6, 1.8);
    let [x, y, _]: [f64; 3] = p
        .collide(&Floor(1), body, [2.0, -0.1, 0.0].into(), 0.6, true)
        .into();
    assert!((x - 1.2).abs() < 1e-9 && y == 0.0, "{x} {y}");
    let [x, y, _]: [f64; 3] = p
        .collide(&Floor(2), body, [2.0, -0.1, 0.0].into(), 0.6, true)
        .into();
    assert!((x - 2.0).abs() < 1e-9 && (y - 0.5).abs() < 1e-9, "{x} {y}");
    assert!(p.enters(&Floor(1), body, body.moved([1.5, 0.0, 0.0].into())));
    assert!(p.is_free(&Floor(1), body));
}
