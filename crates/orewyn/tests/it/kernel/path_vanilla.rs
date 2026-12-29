//! The paths of `orewyn_kernel::path` against those that the mobs of a vanilla
//! server found for the cases of `tests/path`.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn::vanilla::physics::VanillaPhysics;
use orewyn_datapack::Content;
use orewyn_kernel::path::{
    Mode, Mover, Path, PathBlock, PathRequest, PathStates, PathType, PathWorld, Scratch, find_path,
};
use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};
use orewyn_shared::world::{BlockPos, BlockRegistry};
use serde_json::Value;

const RECORDING: &str = include_str!("../../path/recording.json");

/// The data of the version that was recorded.
struct Data {
    blocks: BlockRegistry,
    states: PathStates,
    physics: VanillaPhysics,
}

impl Data {
    fn load(version: &str) -> Self {
        let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
        let text = |name: &str| {
            let path = format!("{data}/{version}/reports/{name}.json");
            std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("{path}: {e}; run `cargo xtask extract-data`"))
        };
        let blocks = BlockRegistry::from_report(&text("blocks")).unwrap();
        let physics = VanillaPhysics::from_report(&text("collision"), &blocks).unwrap();
        let content = Content::vanilla(format!("{data}/{version}").as_ref()).unwrap();
        let states = PathStates::from_report(&text("path"), &blocks, &content.tags).unwrap();
        Self {
            blocks,
            states,
            physics,
        }
    }

    /// The state of a string such as `minecraft:snow[layers=5]`.
    fn state(&self, text: &str) -> u32 {
        let (name, rest) = text.split_once('[').unwrap_or((text, ""));
        let properties: Vec<_> = rest
            .trim_end_matches(']')
            .split(',')
            .filter_map(|p| p.split_once('='))
            .collect();
        self.blocks
            .state_id_or_default(name, &properties)
            .unwrap_or_else(|| panic!("unknown state {text}"))
    }
}

/// The flat world of the recorder with the blocks of one case.
struct Flat<'a> {
    data: &'a Data,
    changed: BTreeMap<[i32; 3], u32>,
    /// Bedrock, dirt and grass.
    ground: [u32; 3],
}

impl BlockReader for Flat<'_> {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        if let Some(&state) = self.changed.get(&[x, y, z]) {
            return Some(state);
        }
        let [bedrock, dirt, grass] = self.ground;
        match y {
            -64 => Some(bedrock),
            -63 | -62 => Some(dirt),
            -61 => Some(grass),
            _ => None,
        }
    }
}

impl PathWorld for Flat<'_> {
    fn min_y(&self) -> i32 {
        -64
    }

    fn max_y(&self) -> i32 {
        319
    }

    fn block(&self, pos: BlockPos) -> PathBlock {
        BlockReader::block(self, pos.x, pos.y, pos.z)
            .map_or(PathBlock::AIR, |s| self.data.states.block(s))
    }

    fn collides(&self, min: [f64; 3], max: [f64; 3]) -> bool {
        !self.data.physics.is_free(
            self,
            Aabb {
                min: min.into(),
                max: max.into(),
            },
        )
    }
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap()
}

fn int(value: &Value) -> i32 {
    i32::try_from(value.as_i64().unwrap()).unwrap()
}

#[allow(clippy::cast_possible_truncation, reason = "recorded Java floats")]
fn float(value: &Value) -> f32 {
    number(value) as f32
}

fn pos(value: &Value) -> BlockPos {
    BlockPos {
        x: int(&value[0]),
        y: int(&value[1]),
        z: int(&value[2]),
    }
}

fn mover(m: &Value) -> Mover {
    let mode = match m["mode"].as_str().unwrap() {
        "walk" => Mode::Walk,
        "swim" => Mode::Swim,
        "fly" => Mode::Fly,
        "climb" => Mode::Climb,
        other => panic!("unknown mode {other}"),
    };
    let at = [0, 1, 2].map(|i| number(&m["pos"][i]));
    let mut mover = Mover::new(mode, at, float(&m["width"]), float(&m["height"]));
    let flag = |name: &str| m[name].as_bool().unwrap();
    mover.step_height = float(&m["step_height"]);
    mover.max_fall = int(&m["max_fall"]);
    mover.follow_range = float(&m["follow_range"]);
    mover.on_ground = flag("on_ground");
    mover.in_water = flag("in_water");
    mover.can_float = flag("can_float");
    mover.can_pass_doors = flag("can_pass_doors");
    mover.can_open_doors = flag("can_open_doors");
    mover.can_walk_over_fences = flag("can_walk_over_fences");
    mover.can_breach = flag("can_breach");
    mover.visit_factor = float(&m["visit_factor"]);
    for (kind, cost) in PathType::ALL
        .into_iter()
        .zip(m["malus"].as_array().unwrap())
    {
        mover.malus.set(kind, float(cost));
    }
    mover
}

/// A path as text: each node, then where it leads.
fn told(path: Option<&Path>) -> String {
    let Some(path) = path else {
        return "no path".to_owned();
    };
    let nodes: Vec<_> = path
        .nodes
        .iter()
        .map(|n| {
            let BlockPos { x, y, z } = n.pos;
            let kind = format!("{:?}", n.kind).to_lowercase();
            format!("{x},{y},{z} {kind} {}", n.malus)
        })
        .collect();
    let BlockPos { x, y, z } = path.target;
    let (reached, distance) = (path.reached, path.distance);
    format!("{} -> {x},{y},{z} {reached} {distance}", nodes.join("; "))
}

/// The recorded path, in the words of [`told`].
fn recorded(path: &Value) -> String {
    if path.is_null() {
        return "no path".to_owned();
    }
    let nodes: Vec<_> = path["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| {
            let BlockPos { x, y, z } = pos(n);
            let kind = n[3].as_str().unwrap().replace('_', "").to_lowercase();
            format!("{x},{y},{z} {kind} {}", float(&n[4]))
        })
        .collect();
    let BlockPos { x, y, z } = pos(&path["target"]);
    let reached = path["reached"].as_bool().unwrap();
    let distance = float(&path["distance"]);
    format!("{} -> {x},{y},{z} {reached} {distance}", nodes.join("; "))
}

#[test]
fn paths_equal_vanillas() {
    let recording: Value = serde_json::from_str(RECORDING).unwrap();
    let data = Arc::new(Data::load(recording["version"].as_str().unwrap()));
    let mut scratch = Scratch::default();
    let mut wrong = Vec::new();
    for case in recording["cases"].as_array().unwrap() {
        let mut changed = BTreeMap::new();
        for run in case["blocks"].as_array().unwrap() {
            let state = data.state(run[0].as_str().unwrap());
            for x in int(&run[1])..=int(&run[4]) {
                changed.insert([x, int(&run[2]), int(&run[3])], state);
            }
        }
        let ground = ["bedrock", "dirt", "grass_block"];
        let world = Flat {
            data: &data,
            changed,
            ground: ground.map(|n| data.state(&format!("minecraft:{n}"))),
        };
        let request = PathRequest {
            entity: orewyn_kernel::EntityId(1),
            mover: mover(&case["mover"]),
            targets: case["targets"]
                .as_array()
                .unwrap()
                .iter()
                .map(pos)
                .collect(),
            reach: int(&case["reach"]),
        };
        let found = told(find_path(&world, &request, &mut scratch).as_ref());
        let vanilla = recorded(&case["path"]);
        if found != vanilla {
            let name = case["name"].as_str().unwrap();
            wrong.push(format!("{name}\n  vanilla {vanilla}\n  Orewyn  {found}"));
        }
    }
    let count = wrong.len();
    assert!(wrong.is_empty(), "{count} differ:\n{}", wrong.join("\n"));
}
