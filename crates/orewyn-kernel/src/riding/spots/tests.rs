//! Where a zombie goes on flat ground after `ride … dismount`, as a vanilla server of
//! version 26.4.1 reports it (`vanilla.json`).

use orewyn_shared::world::physics::Aabb;
use serde::Deserialize;

use super::{Ground, Leaver, PLAYER_POSES, Rule, Vehicle, spot};
use crate::kernel::entities::sizes::living_size;

/// The height of the ground that the vehicles stand on.
const FLOOR: i32 = -60;

/// Full blocks below [`FLOOR`], and nothing above.
struct Flat;

impl Ground for Flat {
    fn top(&self, [_, y, _]: [i32; 3], _: bool) -> Option<f64> {
        (y < FLOOR).then_some(1.0)
    }

    fn free(&self, body: Aabb) -> bool {
        <[f64; 3]>::from(body.min)[1] >= f64::from(FLOOR)
    }

    fn water(&self, _: [i32; 3]) -> bool {
        false
    }

    fn lava(&self, _: [i32; 3]) -> bool {
        false
    }
}

#[derive(Deserialize)]
struct Case {
    vehicle: String,
    position: [f64; 3],
    yaw: f32,
    rider_yaw: f32,
    spot: [f64; 3],
}

fn vehicle(case: &Case) -> Vehicle {
    let name = case.vehicle.as_str();
    let (rule, [width, height]) = match name {
        "oak_boat" | "bamboo_raft" => (Rule::Boat, [1.375, 0.5625]),
        "minecart" => (Rule::Minecart { flipped: false }, [0.98, 0.7]),
        _ => {
            let (width, height, _) = living_size(name).unwrap();
            let rule = match name {
                "horse" | "donkey" | "camel" | "llama" | "skeleton_horse" => Rule::Horse,
                "strider" => Rule::Strider,
                "pig" | "cow" | "sheep" | "wolf" | "nautilus" => Rule::Animal,
                _ => Rule::Top,
            };
            (rule, [f64::from(width), f64::from(height)])
        }
    };
    Vehicle {
        rule,
        position: case.position,
        width,
        height,
        yaw: case.yaw,
    }
}

fn zombie(yaw: f32) -> Leaver {
    Leaver {
        width: f64::from(0.6_f32),
        poses: &[],
        height: f64::from(1.95_f32),
        yaw,
        left_handed: false,
    }
}

#[test]
fn riders_get_off_where_vanilla_puts_them() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("vanilla.json")).unwrap();
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let ours = spot(&Flat, vehicle(case), zombie(case.rider_yaw));
            let off = (0..3).any(|a| (ours[a] - case.spot[a]).abs() > 1e-3);
            off.then(|| {
                let (name, yaw) = (&case.vehicle, case.yaw);
                format!("{name} {yaw}: {:?} not {ours:?}", case.spot)
            })
        })
        .collect();
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

#[test]
fn a_player_with_no_room_to_stand_by_a_boat_gets_off_sneaking() {
    /// A ceiling that leaves a block and a half above the floor.
    struct Low;
    impl Ground for Low {
        fn top(&self, pos: [i32; 3], climbed: bool) -> Option<f64> {
            Flat.top(pos, climbed)
        }
        fn free(&self, body: Aabb) -> bool {
            let top = <[f64; 3]>::from(body.max)[1];
            Flat.free(body) && top <= f64::from(FLOOR) + 1.5
        }
        fn water(&self, _: [i32; 3]) -> bool {
            false
        }
        fn lava(&self, _: [i32; 3]) -> bool {
            false
        }
    }
    let boat = Vehicle {
        rule: Rule::Boat,
        position: [0.5, -60.0, 0.5],
        width: 1.375,
        height: 0.5625,
        yaw: 0.0,
    };
    let player = Leaver {
        poses: PLAYER_POSES,
        ..zombie(0.0)
    };
    let [x, y, z] = spot(&Low, boat, player);
    assert!((x - 0.5).abs() < 1e-3 && (y + 60.0).abs() < 1e-3 && z > 1.7);
}
