//! A case and its recording, as the recordings hold them.

use std::collections::BTreeSet;
use std::path::Path;

use orewyn::vanilla::worldgen::features::StateRegistry;
use serde_json::Value;

/// A position, relative to the origin of the case or in the world.
pub type Pos = [i32; 3];

/// Blocks by position.
pub type Blocks = Vec<(Pos, u32)>;

/// A click on a face of a block with an item, or with the empty hand.
pub struct Use {
    pub item: Option<String>,
    pub against: Pos,
    pub face: String,
    pub cursor: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub sneak: bool,
}

pub enum Step {
    Use(Use),
    /// A use of an item in the air, at what the player looks at, such as of a bucket.
    Air {
        item: String,
        yaw: f32,
        pitch: f32,
    },
    Break(Pos),
    /// A command, run by the player at the origin of the case. `corners` bound what it
    /// changes.
    Command {
        run: String,
        corners: [Pos; 2],
    },
    /// The player, on fire, goes into the block.
    Burn(Pos),
    /// The time of day, in ticks, from here on.
    Time(u64),
    /// So many ticks of scheduled block ticks.
    Ticks(u64),
    /// One random tick of the block, tried so many times.
    Random {
        at: Pos,
        times: u64,
    },
}

/// What vanilla did in a step.
pub enum Seen {
    /// The blocks that differ from the step before.
    Changes(Blocks),
    /// What the tries of one random tick changed.
    Outcomes(Vec<Blocks>),
}

pub struct Case {
    /// Properties that vanilla draws at random, so they are not compared.
    pub ignore: Vec<String>,
    pub setup: Blocks,
    pub steps: Vec<(Step, Seen)>,
}

/// Where the player of the recorder stands.
pub const STAND: [f64; 3] = [0.5, 0.0, -3.5];

fn pos(v: &Value) -> Pos {
    [0, 1, 2].map(|i| i32::try_from(v[i].as_i64().unwrap()).unwrap())
}

fn number(v: &Value) -> f32 {
    #[allow(clippy::cast_possible_truncation, reason = "angles and cursors")]
    let n = v.as_f64().unwrap_or(0.0) as f32;
    n
}

fn text(v: &Value) -> String {
    v.as_str().unwrap().to_owned()
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn state(states: &StateRegistry, v: &Value) -> u32 {
    let text = text(v);
    states
        .parse(&text)
        .unwrap_or_else(|| panic!("no state {text}"))
}

fn blocks(states: &StateRegistry, v: &Value) -> Blocks {
    let mut blocks: Blocks = list(v)
        .iter()
        .map(|c| (pos(c), state(states, &c[3])))
        .collect();
    // The recorder orders negative coordinates as text does.
    blocks.sort_by_key(|([x, y, z], _)| [*y, *z, *x]);
    blocks
}

/// The middle of the face.
fn middle(face: &str) -> [f32; 3] {
    match face {
        "down" => [0.5, 0.0, 0.5],
        "up" => [0.5, 1.0, 0.5],
        "north" => [0.5, 0.5, 0.0],
        "south" => [0.5, 0.5, 1.0],
        "west" => [0.0, 0.5, 0.5],
        _ => [1.0, 0.5, 0.5],
    }
}

fn step(v: &Value) -> Step {
    let count = |key: &str| v[key].as_u64().unwrap();
    match v["do"].as_str().unwrap() {
        "use" => {
            let face = text(&v["face"]);
            let cursor = v["cursor"]
                .as_array()
                .map_or_else(|| middle(&face), |c| [0, 1, 2].map(|i| number(&c[i])));
            Step::Use(Use {
                item: v["item"].as_str().map(str::to_owned),
                against: pos(&v["against"]),
                face,
                cursor,
                yaw: number(&v["yaw"]),
                pitch: number(&v["pitch"]),
                sneak: v["sneak"] == true,
            })
        }
        "air" => Step::Air {
            item: text(&v["item"]),
            yaw: number(&v["yaw"]),
            pitch: number(&v["pitch"]),
        },
        "break" => Step::Break(pos(&v["at"])),
        "command" => Step::Command {
            run: text(&v["run"]),
            corners: [pos(&v["at"]), pos(&v["against"])],
        },
        "burn" => Step::Burn(pos(&v["at"])),
        "step" => Step::Ticks(count("ticks")),
        "time" => Step::Time(count("at_time")),
        "random" => Step::Random {
            at: pos(&v["at"]),
            times: count("times"),
        },
        other => panic!("unknown step {other}"),
    }
}

fn json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

impl Case {
    pub fn read(tests: &Path, name: &str, states: &StateRegistry) -> Self {
        let case = json(&tests.join("cases").join(name));
        let recording = json(&tests.join("recordings").join(name));
        let setup = list(&case["blocks"])
            .iter()
            .map(|b| (pos(&b["at"]), state(states, &b["state"])))
            .collect();
        let steps = list(&case["steps"]);
        let seen = list(&recording["steps"]);
        assert_eq!(
            steps.len(),
            seen.len(),
            "{name}: does not match its recording"
        );
        let steps = steps
            .iter()
            .zip(seen)
            .map(|(s, seen)| {
                let seen = match seen.get("outcomes") {
                    Some(all) => {
                        Seen::Outcomes(list(all).iter().map(|o| blocks(states, o)).collect())
                    }
                    None => Seen::Changes(blocks(states, seen)),
                };
                (step(s), seen)
            })
            .collect();
        let ignore = list(&case["ignore"]).iter().map(text).collect();
        Self {
            ignore,
            setup,
            steps,
        }
    }

    /// Every position of the area that the recorder watched.
    pub fn area(&self) -> BTreeSet<Pos> {
        let named = self.steps.iter().flat_map(|(s, _)| match s {
            Step::Use(u) => vec![u.against],
            Step::Break(at) | Step::Burn(at) | Step::Random { at, .. } => vec![*at],
            Step::Command { corners, .. } => corners.to_vec(),
            Step::Ticks(_) | Step::Time(_) | Step::Air { .. } => Vec::new(),
        });
        let all: Vec<Pos> = self.setup.iter().map(|(p, _)| *p).chain(named).collect();
        let low = [0, 1, 2].map(|i| all.iter().map(|p| p[i]).min().unwrap() - 2);
        let high = [0, 1, 2].map(|i| all.iter().map(|p| p[i]).max().unwrap() + 2);
        let mut out = BTreeSet::new();
        for x in low[0]..=high[0] {
            for y in -1..=high[1] {
                out.extend((low[2]..=high[2]).map(|z| [x, y, z]));
            }
        }
        out
    }
}
