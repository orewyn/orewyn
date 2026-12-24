//! A brain from a case. Memories and activities are numbered as their names appear.

use orewyn_shared::ai::brain::{
    Behaviour, Brain, Control, Gate, Memories, MemoryStatus, Mind, Order, Policy, Schedule, Sensor,
};
use serde_json::Value;

use super::super::script::Script;
use super::super::{list, names, number, text};

pub struct Mob {
    pub brain: Brain<usize, (), usize, Script>,
    /// The names of the memories and activities, by number.
    pub names: Vec<String>,
}

impl Mob {
    pub fn key(&mut self, name: &str) -> usize {
        intern(&mut self.names, name)
    }
}

fn intern(all: &mut Vec<String>, name: &str) -> usize {
    all.iter().position(|n| n == name).unwrap_or_else(|| {
        all.push(name.to_owned());
        all.len() - 1
    })
}

struct Scripted {
    name: String,
    requires: Vec<(usize, MemoryStatus)>,
    ticks: u32,
    /// The activity it asks for when it starts.
    switch: Option<usize>,
}

impl Behaviour<usize, (), usize, Script> for Scripted {
    fn requires(&self) -> &[(usize, MemoryStatus)] {
        &self.requires
    }
    fn duration(&self) -> (u32, u32) {
        (self.ticks, self.ticks)
    }
    fn can_start(&mut self, script: &mut Script, _: &Mind<usize, (), usize>) -> bool {
        !script.has("blocked", &self.name)
    }
    fn start(&mut self, script: &mut Script, mind: &mut Mind<usize, (), usize>) {
        script.note("start", &self.name);
        if let Some(activity) = self.switch {
            mind.set_active_activity_if_possible(activity);
        }
    }
    fn can_continue(&mut self, script: &mut Script, _: &Mind<usize, (), usize>) -> bool {
        script.has("keep", &self.name)
    }
    fn tick(&mut self, script: &mut Script, _: &mut Mind<usize, (), usize>) {
        script.note("tick", &self.name);
    }
    fn stop(&mut self, script: &mut Script, _: &mut Mind<usize, (), usize>) {
        script.note("stop", &self.name);
    }
}

struct Eyes {
    name: String,
    rate: u32,
    writes: Vec<(usize, String)>,
    keys: Vec<usize>,
}

impl Sensor<usize, (), Script> for Eyes {
    fn scan_rate(&self) -> u32 {
        self.rate
    }
    fn memories(&self) -> &[usize] {
        &self.keys
    }
    fn sense(&mut self, script: &mut Script, memories: &mut Memories<usize, ()>) {
        script.note("sense", &self.name);
        for (key, name) in &self.writes {
            if script.has("sees", name) {
                memories.set(*key, ());
            } else {
                memories.erase(*key);
            }
        }
    }
}

/// The delay that the case gives each sensor, where a mob draws one.
struct Delay(u32);

impl orewyn_shared::ai::AiRandom for Delay {
    fn below(&mut self, _: u32) -> u32 {
        self.0
    }
}

fn requires(all: &mut Vec<String>, of: &Value) -> Vec<(usize, MemoryStatus)> {
    let conditions = of["requires"].as_object().into_iter().flatten();
    conditions
        .map(|(name, status)| {
            let status = match status.as_str() {
                Some("present") => MemoryStatus::Present,
                Some("absent") => MemoryStatus::Absent,
                _ => MemoryStatus::Registered,
            };
            (intern(all, name), status)
        })
        .collect()
}

fn keys(all: &mut Vec<String>, value: &Value) -> Vec<usize> {
    names(value).iter().map(|n| intern(all, n)).collect()
}

fn control(all: &mut Vec<String>, spec: &Value) -> Control<usize, (), usize, Script> {
    let Some(gate) = spec.get("gate") else {
        return Control::new(Scripted {
            name: text(&spec["name"]),
            requires: requires(all, spec),
            ticks: u32::try_from(spec["ticks"].as_u64().unwrap_or(60)).unwrap_or(60),
            switch: spec["switch"].as_str().map(|a| intern(all, a)),
        });
    };
    let policy = match gate["policy"].as_str() {
        Some("run_one") => Policy::RunOne,
        _ => Policy::TryAll,
    };
    let mut built = Gate::new(Order::Ordered, policy);
    for (key, status) in requires(all, gate) {
        built = built.requiring(key, status);
    }
    for key in keys(all, &gate["erase"]) {
        built = built.erasing_on_exit(key);
    }
    for child in list(&gate["behaviours"]) {
        built = built.with(1, control(all, child));
    }
    built.into()
}

pub fn mob(case: &Value) -> Mob {
    let mut all = Vec::new();
    let default = intern(&mut all, &text(&case["default"]));
    let mut brain = Brain::new(default);
    brain.set_core_activities(&keys(&mut all, &case["core"]));
    for key in keys(&mut all, &case["memories"]) {
        brain.memories.register(key);
    }
    for spec in list(&case["sensors"]) {
        let writes: Vec<(usize, String)> = names(&spec["memories"])
            .into_iter()
            .map(|name| (intern(&mut all, &name), name))
            .collect();
        let sensor = Eyes {
            name: text(&spec["name"]),
            rate: u32::try_from(number(&spec["rate"])).unwrap_or_default(),
            keys: writes.iter().map(|(key, _)| *key).collect(),
            writes,
        };
        let delay = u32::try_from(number(&spec["delay"])).unwrap_or_default();
        brain.add_sensor(sensor, &mut Delay(delay));
    }
    for spec in list(&case["activities"]) {
        let id = intern(&mut all, &text(&spec["name"]));
        let conditions = requires(&mut all, spec);
        let erase = keys(&mut all, &spec["erase"]);
        let behaviours: Vec<_> = list(&spec["behaviours"])
            .map(|b| {
                let priority = i32::try_from(number(&b["priority"])).unwrap_or_default();
                (priority, control(&mut all, b))
            })
            .collect();
        brain.add_activity(id, &conditions, &erase, behaviours);
    }
    if case["schedule"].as_bool() == Some(true) {
        brain.set_schedule(villager_schedule(&mut all));
    }
    brain.use_default_activity();
    Mob { brain, names: all }
}

/// The `villager_activity` track of vanilla's `timeline/villager_schedule.json`.
fn villager_schedule(all: &mut Vec<String>) -> Schedule<usize> {
    let frames = [
        (10, "idle"),
        (2000, "work"),
        (9000, "meet"),
        (11_000, "idle"),
        (12_000, "rest"),
    ];
    Schedule::new(frames.map(|(at, name)| (at, intern(all, name))).to_vec())
}
