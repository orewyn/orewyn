//! `time`, `setworldspawn` and `stop`.

use crate::model::command::Invocation;
use orewyn_shared::world::behaviour::BlockView;

use super::Source;
use super::players::coordinates;
use crate::kernel::tick::State;

/// Ticks in a day.
const DAY: u64 = 24_000;

/// Acts on the world of the sender: each world has its own time.
pub(super) fn time(st: &mut State, by: Source, i: &Invocation) {
    let world = st.world_of_source(by);
    // As in vanilla, the Nether has no clock of its own to read or set.
    let gametime = i.syntax == 3 && i.arg("what") == "gametime";
    let nether = st
        .chunks
        .get(&world)
        .is_some_and(|c| c.dimension_type() == "minecraft:the_nether");
    if nether && !gametime {
        return st.reply(
            by,
            "There is no default clock in dimension minecraft:the_nether",
        );
    }
    let now = *st.time_of(&world);
    let ticks = i.arg("ticks").parse::<u64>().unwrap_or(0);
    let day = match i.syntax {
        0 => match i.arg("marker") {
            "noon" => 6000,
            "night" => 13_000,
            "midnight" => 18_000,
            _ => 1000,
        },
        1 => ticks,
        2 => now.day.saturating_add(ticks),
        _ => {
            let value = match i.arg("what") {
                "gametime" => now.game,
                "day" => now.day / DAY,
                _ => now.day % DAY,
            };
            return st.answer(by, &format!("The time is {value}"));
        }
    };
    st.set_day_time(&world, day);
    st.success(by, &format!("Set the time to {day}"));
}

pub(super) fn set_spawn(st: &mut State, by: Source, i: &Invocation) {
    let here = st.position_of(by).block();
    let to = match i.args.get("location") {
        Some(text) => coordinates(text, here),
        None => Some(here.map(f64::floor)),
    };
    let Some([x, y, z]) = to else {
        return st.reply(by, "Not a position");
    };
    let world = st.world_of_source(by);
    st.set_world_spawn(&world, (x, y, z));
    st.success(by, &format!("Set the world spawn point to {x}, {y}, {z}"));
}

pub(super) fn stop(st: &mut State, by: Source, _: &Invocation) {
    st.success(by, "Stopping the server");
    st.stats.request_stop();
}

impl State {
    /// Moves the spawn point of a world.
    fn set_world_spawn(&mut self, world: &str, spawn: (f64, f64, f64)) {
        self.worlds.set_spawn(world, spawn);
        self.commands.spawns.set(world, spawn);
    }
}
