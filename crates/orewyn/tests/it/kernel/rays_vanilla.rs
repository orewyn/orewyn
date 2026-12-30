//! `vanilla:physics` traces blocks as vanilla's clip does: each ray of `tests/rays` against
//! what vanilla hit (`cargo xtask extract-data` makes the data).

use std::collections::BTreeMap;

use orewyn::vanilla::physics::VanillaPhysics;
use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::behaviour::Side;
use orewyn_shared::world::physics::{BlockReader, Physics};
use orewyn_shared::world::rays::{Blocks, Fluids, Shape};
use serde_json::Value;

use crate::common::vanilla;

const RECORDING: &str = include_str!("../../rays/recording.json");

struct Placed(BTreeMap<[i32; 3], u32>);

impl BlockReader for Placed {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        Some(self.0.get(&[x, y, z]).copied().unwrap_or(0))
    }
}

fn int(v: &Value) -> i32 {
    i32::try_from(v.as_i64().unwrap()).unwrap()
}

fn point(v: &Value) -> [f64; 3] {
    [0, 1, 2].map(|i| v[i].as_f64().unwrap())
}

fn side(v: &Value) -> Side {
    match v.as_str().unwrap() {
        "down" => Side::Down,
        "up" => Side::Up,
        "north" => Side::North,
        "south" => Side::South,
        "west" => Side::West,
        _ => Side::East,
    }
}

fn physics() -> VanillaPhysics {
    let text = |report: &str| {
        let path = vanilla::dir().join(format!("reports/{report}.json"));
        std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{}: {e}; run `cargo xtask extract-data`", path.display()))
    };
    let blocks = BlockRegistry::from_report(&text("blocks")).unwrap();
    VanillaPhysics::from_report(&text("collision"), &blocks).unwrap()
}

#[test]
fn a_ray_hits_the_blocks_that_vanilla_hits() {
    let physics = physics();
    let recording: Value = serde_json::from_str(RECORDING).unwrap();
    let mut wrong = Vec::new();
    for case in recording["cases"].as_array().unwrap() {
        let placed = case["blocks"].as_array().unwrap().iter();
        let world = Placed(
            placed
                .map(|b| {
                    let state = u32::try_from(int(&b[3])).unwrap();
                    ([int(&b[0]), int(&b[1]), int(&b[2])], state)
                })
                .collect(),
        );
        for ray in case["rays"].as_array().unwrap() {
            let what = Blocks {
                shape: match ray["shape"].as_str().unwrap() {
                    "collision" => Shape::Collision,
                    _ => Shape::Outline,
                },
                fluids: match ray["fluids"].as_str().unwrap() {
                    "sources" => Fluids::Sources,
                    "any" => Fluids::Any,
                    _ => Fluids::None,
                },
                through: Vec::new(),
            };
            let hit = physics.trace(
                &world,
                point(&ray["from"]).into(),
                point(&ray["to"]).into(),
                &what,
            );
            let vanilla = &ray["hit"];
            let same = match &hit {
                None => vanilla.is_null(),
                Some(hit) => {
                    !vanilla.is_null()
                        && <[i32; 3]>::from(hit.pos) == [0, 1, 2].map(|i| int(&vanilla["pos"][i]))
                        && hit.face == side(&vanilla["face"])
                        && hit.state == u32::try_from(int(&vanilla["state"])).unwrap()
                        && <[f64; 3]>::from(hit.point)
                            .iter()
                            .zip(point(&vanilla["point"]))
                            .all(|(a, b)| (a - b).abs() < 1.0e-5)
                }
            };
            if !same {
                wrong.push(format!("{}: {ray} but Orewyn {hit:?}", case["name"]));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} rays differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
