//! What the keys of a movement case hold on each tick.

#![allow(clippy::unwrap_used, reason = "test setup fails loudly")]

use orewyn_shared::world::physics::Keys;
use serde_json::Value;

/// The keys of one tick and how the player looked in it.
#[derive(Clone, Copy)]
pub struct Steering {
    pub keys: Keys,
    pub rot: [f32; 2],
}

/// The keys and looks of a case, tick by tick, as `MovementOracle` holds them.
#[expect(clippy::cast_possible_truncation, reason = "Java reads a float")]
pub fn steering(parts: &Value) -> Vec<Steering> {
    let mut rot = [0.0_f32; 2];
    let mut out = Vec::new();
    for part in parts.as_array().unwrap() {
        let held: Vec<&str> = part["hold"].as_str().unwrap().split(' ').collect();
        let on = |key: &str| held.contains(&key);
        let keys = Keys {
            forward: on("forward"),
            back: on("back"),
            left: on("left"),
            right: on("right"),
            jump: on("jump"),
            sneak: on("sneak"),
            sprint: on("sprint"),
            use_item: on("use"),
        };
        let pair = |name: &str| part.get(name).map(pair_of);
        for tick in 0..part["ticks"].as_u64().unwrap() {
            if let Some([yaw, pitch]) = pair("look").filter(|_| tick == 0) {
                rot = [yaw as f32, pitch as f32];
            }
            if let Some([yaw, pitch]) = pair("turn") {
                rot[0] += yaw as f32;
                rot[1] = (rot[1] + pitch as f32).clamp(-90.0, 90.0);
            }
            out.push(Steering { keys, rot });
        }
    }
    out
}

fn pair_of(v: &Value) -> [f64; 2] {
    std::array::from_fn(|i| v[i].as_f64().unwrap())
}
