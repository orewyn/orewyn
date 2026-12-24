//! Thrown things fly and hit as in vanilla, tick by tick (`cargo xtask projectile-record`).

use orewyn::kernel::projectiles::{Flight, Hit};
use orewyn_shared::world::physics::{Aabb, BlockReader};
use serde_json::Value;

use orewyn::vanilla::physics::VanillaPhysics;

use crate::common::{flat, vanilla};

struct Area {
    /// The corners of each filled box, with its state.
    blocks: Vec<([i32; 3], [i32; 3], u32)>,
}

impl BlockReader for Area {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        let inside = |(from, to, _): &&([i32; 3], [i32; 3], u32)| {
            (0..3).all(|a| (from[a]..=to[a]).contains(&[x, y, z][a]))
        };
        Some(self.blocks.iter().rev().find(inside).map_or(0, |b| b.2))
    }
}

fn floats(value: &Value) -> Vec<f64> {
    let values = value.as_array().expect("a list of numbers");
    values
        .iter()
        .map(|v| v.as_f64().expect("a number"))
        .collect()
}

fn three(value: &Value) -> [f64; 3] {
    floats(value).try_into().expect("three numbers")
}

fn read(kind: &str, name: &str) -> Value {
    let path = format!(
        "{}/tests/vanilla/projectiles/{kind}/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).expect("JSON")
}

#[test]
fn flights_match_vanilla_tick_for_tick() {
    let registry = flat::registry();
    let report = vanilla::dir().join("reports/collision.json");
    let report = std::fs::read_to_string(report).expect("run `cargo xtask extract-data`");
    let physics = VanillaPhysics::from_report(&report, &registry).expect("the collision report");
    for name in [
        "open_air",
        "blocks_and_water",
        "targets",
        "arrows",
        "tridents",
        "wind",
        "rockets",
        "burst",
    ] {
        let case = read("cases", name);
        let recording = read("recordings", name);
        let blocks = case["blocks"].as_array().expect("blocks").iter();
        let area = Area {
            blocks: blocks
                .map(|b| {
                    let corner = |key: &str| {
                        let values = serde_json::from_value(b[key].clone());
                        values.expect("three whole numbers")
                    };
                    let name = b["state"].as_str().expect("a state");
                    let state = registry.state_id_or_default(name, &[]).expect("a state");
                    (corner("from"), corner("to"), state)
                })
                .collect(),
        };
        // Armour stands.
        let targets: Vec<Aabb> = case["targets"]
            .as_array()
            .expect("targets")
            .iter()
            .map(|t| Aabb::of_entity(three(t), f64::from(0.5_f32), f64::from(1.975_f32)))
            .collect();
        let throws = case["throws"].as_array().expect("throws");
        for (throw, flight) in throws
            .iter()
            .zip(recording["flights"].as_array().expect("flights"))
        {
            let (position, velocity) = (three(&throw["position"]), three(&throw["velocity"]));
            let arrow = throw["kind"] == "arrow" || throw["kind"] == "trident";
            let rocket = throw["kind"] == "firework_rocket";
            let starred = throw["stars"].as_u64().is_some_and(|n| n > 0);
            let mut ours = match throw["kind"].as_str() {
                Some("wind_charge") => Flight::wind(position, velocity),
                Some("firework_rocket") => {
                    let angled = throw["angled"].as_bool().unwrap_or(false);
                    Flight::rocket(position, velocity, angled)
                }
                Some("arrow") => Flight::arrow(position, velocity),
                Some("trident") => Flight::trident(position, velocity),
                _ => Flight::thrown(position, velocity),
            };
            let ticks = flight.as_array().expect("ticks");
            let trident = throw["kind"] == "trident";
            // A trident hits one entity, then nothing.
            let mut spent = false;
            for (tick, at) in ticks.iter().enumerate() {
                let in_the_way = if spent { &[][..] } else { &targets };
                let hit: Option<Hit> = ours.advance(&area, &physics, in_the_way);
                let bounced = trident && matches!(hit, Some(Hit::Entity(_)));
                spent |= bounced;
                let at = floats(at);
                // An arrow or a trident stays in a block and a rocket without stars flies on;
                // all else that hits is gone.
                let stays = arrow || (rocket && !starred);
                let gone = !bounced && hit.is_some_and(|h| !(stays && matches!(h, Hit::Block(_))));
                let mut seen = ours.position.to_vec();
                if !gone {
                    seen.extend(ours.velocity);
                }
                assert_eq!(seen, at, "{name}, {throw}, tick {}", tick + 1);
                assert_eq!(gone, at.len() == 3, "{name}, {throw}, tick {}", tick + 1);
            }
        }
    }
}
