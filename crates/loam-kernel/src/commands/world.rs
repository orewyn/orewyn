//! `setworldspawn` and `stop`.

use loam_model::command::Invocation;

use super::Source;
use super::players::coordinates;
use crate::tick::State;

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
    st.reply(by, &format!("Set the world spawn point to {x}, {y}, {z}"));
}

pub(super) fn stop(st: &mut State, by: Source, _: &Invocation) {
    st.reply(by, "Stopping the server");
    st.stats.request_stop();
}

impl State {
    /// Moves the spawn point of a world.
    fn set_world_spawn(&mut self, world: &str, spawn: (f64, f64, f64)) {
        self.worlds.set_spawn(world, spawn);
        self.commands.spawns.set(world, spawn);
    }
}
