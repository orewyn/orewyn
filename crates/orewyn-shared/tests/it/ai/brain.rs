//! The brain cases.

mod build;

use orewyn_shared::world::ticks::TickRandom;
use serde_json::{Map, Value, json};

use self::build::{Mob, mob};
use super::script::Script;
use super::{list, names, number, recorded, text};

fn play_step(mob: &mut Mob, script: &mut Script, step: &Value, time: i64) {
    let mut random = TickRandom::new(&[1]);
    for (name, ticks) in step["set"].as_object().into_iter().flatten() {
        let key = mob.key(name);
        match ticks.as_i64() {
            Some(ticks) => mob.brain.memories_mut().set_for(key, (), ticks),
            None => mob.brain.memories_mut().set(key, ()),
        }
    }
    for name in names(&step["erase"]) {
        let key = mob.key(&name);
        mob.brain.memories_mut().erase(key);
    }
    if step["first_valid"].is_array() {
        let order: Vec<usize> = names(&step["first_valid"])
            .iter()
            .map(|a| mob.key(a))
            .collect();
        mob.brain.set_active_activity_to_first_valid(&order);
    }
    if step["possible"].is_string() {
        let activity = mob.key(&text(&step["possible"]));
        mob.brain.set_active_activity_if_possible(activity);
    }
    if step["schedule_at"].is_number() {
        mob.brain
            .update_from_schedule(time, number(&step["schedule_at"]));
    }
    if step["stop_all"].as_bool() == Some(true) {
        mob.brain.stop_all(script, &mut random, time);
    } else if step["tick"].as_bool().unwrap_or(true) {
        mob.brain.tick(script, &mut random, time);
    }
}

/// The brain's state after a step, in the shape of the recording.
fn state(mob: &Mob, script: &Script) -> Value {
    let mut active: Vec<&str> = (0..mob.names.len())
        .filter(|a| mob.brain.is_active(*a))
        .map(|a| mob.names[a].as_str())
        .collect();
    active.sort_unstable();
    let mut memories = Map::new();
    for (key, name) in mob.names.iter().enumerate() {
        if mob.brain.memories().has(key) {
            memories.insert(name.clone(), json!(mob.brain.memories().expires_in(key)));
        }
    }
    json!({ "active": active, "memories": memories, "log": script.log })
}

#[test]
fn brains_choose_activities_and_behaviours_as_vanilla_does() {
    for (case, answer) in recorded("brains") {
        let mut mob = mob(&case);
        let mut script = Script::default();
        let mut time = 100;
        let answers: Vec<&Value> = list(&answer["steps"]).collect();
        assert_eq!(list(&case["steps"]).count(), answers.len());
        for (at, (step, vanilla)) in list(&case["steps"]).zip(answers).enumerate() {
            time += step["after"].as_i64().unwrap_or(1);
            script.next(step);
            play_step(&mut mob, &mut script, step, time);
            assert_eq!(
                &state(&mob, &script),
                vanilla,
                "{}, step {at}",
                case["name"]
            );
        }
    }
}
