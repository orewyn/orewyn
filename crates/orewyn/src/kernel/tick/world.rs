//! The steps of a tick that move the worlds: what stands still while the
//! instance is paused, between the events and the plugin systems.

use crate::kernel::replay::clock;
use crate::kernel::tick::State;

/// A step of the simulation and its name in the step times.
type Step = (&'static str, fn(&mut State));

impl State {
    /// Ticks the worlds. While they are paused, chunks still load and stream
    /// to who joins, and nothing else moves.
    /// Returns whether a periodic save was announced.
    pub(super) fn tick_world(&mut self) -> bool {
        let paused = self.pause();
        // Before anything else of the tick moves, as in vanilla.
        self.tick_functions(paused);
        if !paused {
            self.tick_clocks();
            self.tick_borders();
            self.tick_client_rules();
            self.autosave_values();
            self.tick_weather();
        }
        self.poll_locate();
        self.poll_placements();
        if !paused {
            self.tick_tickets();
        }
        let writes = self.autosaves();
        self.chunks.values_mut().for_each(|c| c.autosave = writes);
        let autosave = self.begin_autosave();
        self.next_point();
        self.timed("chunks", |st| {
            let changed = st.tick_chunks_and_runs(autosave);
            for (world, report) in &changed {
                st.wake_loaded(world, &report.ready);
            }
            st.follow_cameras();
            st.stream_chunks(&changed);
        });
        self.post_raised();
        if paused {
            self.skip_block_ticks();
        } else {
            #[cfg(debug_assertions)]
            self.round_trip_players();
            self.simulate();
        }
        autosave
    }

    fn simulate(&mut self) {
        for (name, step) in Self::CROSSING {
            self.step(name, *step);
        }
        self.staged.fill(&mut self.store, self.chunks.keys());
        for (name, step) in Self::EACH_WORLD {
            self.world_step(name, *step);
        }
        for (name, step) in Self::SHARED {
            self.step(name, *step);
        }
    }

    /// The first steps of the simulation, which cross worlds.
    const CROSSING: &[Step] = &[("portals", Self::tick_portals)];

    /// The steps that each world runs for itself, in the order they run.
    const EACH_WORLD: &[Step] = &[
        ("push_carts", Self::push_carts),
        ("boats", Self::tick_boats),
        ("find_touching", Self::find_touching),
        ("shut_lost_lids", Self::shut_lost_lids),
        ("blocks", Self::tick_blocks),
        ("dispensers", Self::tick_dispensers),
        ("structure_signals", Self::tick_structure_signals),
        ("block_entities", Self::tick_block_entities),
        ("detectors", Self::tick_detectors),
        ("spawning", Self::tick_spawning),
        ("wounds", Self::tick_wounds),
        ("mob_effects", Self::tick_mob_effects),
        ("leashes", Self::tick_leashes),
        ("hunting", Self::tick_hunting),
        ("anger", Self::tick_anger),
        ("native_mobs", Self::tick_native_mobs),
        ("life", Self::tick_life),
        ("living", Self::tick_living),
        ("riders", Self::carry_on_bodies),
        ("drops", Self::tick_drops),
        ("mob_pickup", Self::tick_mob_pickup),
        ("lightning", Self::tick_lightning),
        ("projectiles", Self::tick_projectiles),
        ("hoppers", Self::tick_hoppers),
        ("count_time", Self::count_time),
        ("contacts", Self::tick_contacts),
        ("sunburn", Self::tick_sunburn),
        ("environment", Self::tick_environment),
        ("status_effects", Self::tick_status_effects),
        ("hunger", Self::tick_hunger),
        ("flight", Self::tick_flight),
    ];

    /// The last steps, which move players between worlds and change clocks that worlds
    /// share.
    const SHARED: &[Step] = &[
        ("rest", Self::tick_rest),
        ("spread", Self::tick_spread),
        ("compasses", Self::tick_compasses),
        ("advancements", Self::tick_advancements),
    ];

    /// A step whose changes of the store wait until it ends, before any plugin hears of it.
    fn world_step(&mut self, name: &'static str, work: fn(&mut Self)) {
        self.next_point();
        self.staged.begin(&self.store);
        self.timed(name, work);
        self.staged.apply(&mut self.store, &self.handles);
        self.post_raised();
    }

    /// One step of the tick: what waits is taken in before it, and what it raises is posted
    /// when it ends.
    pub(super) fn step(&mut self, name: &'static str, work: fn(&mut Self)) {
        self.next_point();
        self.timed(name, work);
        self.post_raised();
    }

    /// Runs `work` and records how long it took under `step`.
    pub(super) fn timed<T>(&mut self, step: &'static str, work: impl FnOnce(&mut Self) -> T) -> T {
        let began = clock::now();
        let out = work(self);
        self.stats.steps.add(step, began.elapsed());
        out
    }

    /// Paths and sensors, which answer about the world after its changes.
    pub(super) fn tick_senses(&mut self) {
        self.tick_paths();
        self.tick_sensors();
    }
}
