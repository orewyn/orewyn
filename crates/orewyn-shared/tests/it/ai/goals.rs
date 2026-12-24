//! The goal cases.

use orewyn_shared::ai::goals::{Flag, Flags, Goal, GoalSelector};
use serde_json::Value;

use super::script::Script;
use super::{list, names, recorded, text};

struct Scripted {
    name: String,
    flags: Flags,
    interruptable: bool,
    every_tick: bool,
}

impl Goal<Script> for Scripted {
    fn flags(&self) -> Flags {
        self.flags
    }
    fn can_use(&mut self, script: &mut Script) -> bool {
        script.has("can_use", &self.name)
    }
    fn can_continue(&mut self, script: &mut Script) -> bool {
        script.has("can_continue", &self.name)
    }
    fn is_interruptable(&self) -> bool {
        self.interruptable
    }
    fn start(&mut self, script: &mut Script) {
        script.note("start", &self.name);
    }
    fn stop(&mut self, script: &mut Script) {
        script.note("stop", &self.name);
    }
    fn every_tick(&self) -> bool {
        self.every_tick
    }
    fn tick(&mut self, script: &mut Script) {
        script.note("tick", &self.name);
    }
}

fn flag(name: &str) -> Flag {
    match name {
        "move" => Flag::Move,
        "look" => Flag::Look,
        "jump" => Flag::Jump,
        _ => Flag::Target,
    }
}

fn play(case: &Value) -> Vec<Vec<String>> {
    let mut selector = GoalSelector::default();
    for spec in list(&case["goals"]) {
        let flags: Vec<Flag> = names(&spec["flags"]).iter().map(|f| flag(f)).collect();
        let goal = Scripted {
            name: text(&spec["name"]),
            flags: Flags::of(&flags),
            interruptable: spec["interruptable"].as_bool().unwrap_or(true),
            every_tick: spec["every_tick"].as_bool().unwrap_or(false),
        };
        selector.add(
            i32::try_from(super::number(&spec["priority"])).unwrap_or_default(),
            goal,
        );
    }
    let mut script = Script::default();
    let steps = list(&case["steps"]).map(|step| {
        script.next(step);
        for name in names(&step["disable"]) {
            selector.set_flag_enabled(flag(&name), false);
        }
        for name in names(&step["enable"]) {
            selector.set_flag_enabled(flag(&name), true);
        }
        if step["full"].as_bool().unwrap_or(true) {
            selector.tick(&mut script);
        } else {
            selector.tick_running(&mut script, false);
        }
        script.log.clone()
    });
    steps.collect()
}

#[test]
fn goals_start_tick_and_stop_as_in_vanilla() {
    for (case, answer) in recorded("goals") {
        let vanilla: Vec<Vec<String>> = list(&answer["steps"]).map(names).collect();
        assert_eq!(play(&case), vanilla, "{}", case["name"]);
    }
}
