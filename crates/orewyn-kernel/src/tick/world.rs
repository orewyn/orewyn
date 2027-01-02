//! The steps of a tick that move the worlds: what stands still while the
//! instance is paused, between the events and the plugin systems.

use crate::kernel::handles;
use crate::kernel::step_times;
use crate::kernel::tick::State;

mod held;

pub(crate) use held::Held;

/// A step of the simulation: its name in the step times, what it does, and whether it runs
/// while the game is frozen.
type Step = (&'static str, fn(&mut State), Frozen);

/// What a step does while the game is frozen.
#[derive(Clone, Copy, PartialEq)]
enum Frozen {
    /// The step is left out.
    Stands,
    /// The step runs: it moves players, or it leaves out what stands still itself.
    Goes,
}

use Frozen::{Goes, Stands};

impl State {
    /// Ticks the worlds. While they are paused, chunks still load and stream
    /// to who joins, and nothing else moves.
    /// Returns whether a periodic save was announced.
    pub(super) fn tick_world(&mut self) -> bool {
        let paused = self.timed("pause", Self::pause);
        if !paused {
            self.timed("game_tick", Self::start_game_tick);
        }
        // Before anything else of the tick moves, as in vanilla.
        let stands = paused || self.ticking.stands();
        self.timed("functions", |st| st.tick_functions(stands));
        if !paused {
            self.timed("clocks", Self::tick_clocks);
            self.timed("borders", Self::tick_borders);
            self.timed("client_rules", Self::tick_client_rules);
            self.timed("autosave_values", Self::autosave_values);
            self.timed("weather", Self::tick_weather);
            self.timed("show_ticking", Self::show_ticking);
        }
        self.timed("locate", Self::poll_locate);
        self.timed("placements", Self::poll_placements);
        if !paused {
            self.timed("tickets", Self::tick_tickets);
        }
        let autosave = self.timed("begin_autosave", |st| {
            let writes = st.autosaves();
            st.chunks.values_mut().for_each(|c| c.autosave = writes);
            st.begin_autosave()
        });
        self.next_point();
        self.timed("chunks", |st| {
            // What commands did to claimed blocks is answered before the clock of blocks
            // moves on, so their plugins count their ticks from where the core does (ADR-0651).
            st.run_claimed();
            st.begin_block_tick(paused);
            let changed = st.tick_chunks_and_runs(autosave);
            for (world, report) in &changed {
                st.wake_loaded(world, &report.ready);
            }
            st.follow_cameras();
            st.stream_chunks(&changed);
        });
        self.post_raised();
        if !paused {
            #[cfg(debug_assertions)]
            {
                self.check_roster();
                self.round_trip_split();
            }
            self.simulate();
        }
        autosave
    }

    fn simulate(&mut self) {
        self.mark_simulated();
        for &(name, step, _) in self.due(Self::CROSSING) {
            self.step(name, step);
        }
        self.note_players();
        self.staged.fill(&mut self.store, self.chunks.keys());
        for &(name, step, _) in self.due(Self::EACH_WORLD) {
            self.world_step(name, step);
        }
        for &(name, step, _) in self.due(Self::SHARED) {
            self.step(name, step);
        }
        // Once for the tick, however many worlds tick their blocks, and only after them:
        // each step before takes in what clients sent, which must find the blocks ticked.
        if !self.blocks.stand {
            self.stats.pace().take_block_step();
        }
    }

    /// Makes the sets of simulated chunks, once the chunks of the tick are loaded.
    fn mark_simulated(&mut self) {
        let revision = self.activity.revision();
        for (world, chunks) in &mut self.chunks {
            chunks.mark_simulated(revision, self.activity.footprint(world));
        }
    }

    /// The steps of `steps` that run in this tick.
    fn due(&self, steps: &'static [Step]) -> impl Iterator<Item = &'static Step> + use<> {
        let stands = self.ticking.stands();
        steps.iter().filter(move |step| !stands || step.2 == Goes)
    }

    /// The first steps of the simulation, which cross worlds.
    const CROSSING: &[Step] = &[("portals", Self::tick_portals, Goes)];

    /// The steps that each world runs for itself, in the order they run.
    const EACH_WORLD: &[Step] = &[
        ("push_carts", Self::push_carts, Stands),
        ("boats", Self::tick_boats, Goes),
        ("find_touching", Self::find_touching, Goes),
        ("shut_lost_lids", Self::shut_lost_lids, Goes),
        ("blocks", Self::tick_blocks, Goes),
        ("dispensers", Self::tick_dispensers, Stands),
        ("structure_signals", Self::tick_structure_signals, Stands),
        ("block_entities", Self::tick_block_entities, Stands),
        ("detectors", Self::tick_detectors, Stands),
        ("hanging", Self::tick_hanging, Stands),
        ("armor_stands", Self::tick_armor_stands, Stands),
        ("spawning", Self::tick_spawning, Stands),
        ("inhabited", Self::tick_inhabited, Stands),
        ("wounds", Self::tick_wounds, Goes),
        ("bodies", Self::take_bodies, Goes),
        ("mob_effects", Self::tick_mob_effects, Goes),
        ("leashes", Self::tick_leashes, Goes),
        ("hunting", Self::tick_hunting, Goes),
        ("anger", Self::tick_anger, Goes),
        ("native_mobs", Self::tick_native_mobs, Goes),
        ("life", Self::tick_life, Goes),
        ("living", Self::tick_living, Goes),
        ("riders", Self::carry_on_bodies, Goes),
        ("crowding", Self::tick_crowding, Stands),
        ("drops", Self::tick_drops, Goes),
        ("mob_pickup", Self::tick_mob_pickup, Goes),
        ("lightning", Self::tick_lightning, Goes),
        ("projectiles", Self::tick_projectiles, Goes),
        ("hoppers", Self::tick_hoppers, Stands),
        ("claimed_entities", Self::tick_claimed_entities, Stands),
        ("contacts", Self::tick_contacts, Goes),
        ("sunburn", Self::tick_sunburn, Goes),
        ("environment", Self::tick_environment, Goes),
        ("status_effects", Self::tick_status_effects, Goes),
        ("hunger", Self::tick_hunger, Goes),
        ("held_uses", Self::tick_held_uses, Goes),
        ("charges", Self::tick_charges, Goes),
        ("block_holds", Self::tick_block_holds, Goes),
        // After every step that starts or ends a use.
        ("used_hands", Self::show_used_hands, Goes),
        ("flight", Self::tick_flight, Goes),
    ];

    /// The last steps, which move players between worlds and change clocks that worlds
    /// share.
    const SHARED: &[Step] = &[
        // After every world, as vanilla's. The end of a test puts back rules, clocks and
        // borders, which worlds can share.
        ("game_tests", Self::tick_game_tests, Stands),
        ("rest", Self::tick_rest, Goes),
        ("spread", Self::tick_spread, Goes),
        ("compasses", Self::tick_compasses, Goes),
        ("maps", Self::tick_maps, Goes),
        ("advancements", Self::tick_advancements, Goes),
    ];

    /// A step whose changes of the store, and what it does outside the world it runs for, wait
    /// until it ends, before any plugin hears of it.
    fn world_step(&mut self, name: &'static str, work: fn(&mut Self)) {
        self.next_point();
        // What appeared since the last step gets its handle before this one.
        self.store.issue_handles(&self.handles);
        self.staged.begin(&self.store);
        handles::sealed(true, || self.timed(name, work));
        self.staged.apply(&mut self.store, &self.handles);
        self.apply_held();
        self.post_after_step();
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
        let began = step_times::begin();
        let out = work(self);
        self.stats.steps.add(step, began);
        out
    }

    /// Paths and sensors, which answer about the world after its changes.
    pub(super) fn tick_senses(&mut self) {
        self.tick_paths();
        self.tick_sensors();
        self.tick_vibrations();
    }
}
