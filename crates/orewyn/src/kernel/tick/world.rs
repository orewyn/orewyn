//! The steps of a tick that move the worlds: what stands still while the
//! instance is paused, between the events and the plugin systems.

use crate::kernel::tick::State;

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
        let changed = self.tick_chunks_and_runs(autosave);
        for (world, report) in &changed {
            self.wake_loaded(world, &report.ready);
        }
        self.follow_cameras();
        self.stream_chunks(&changed);
        if paused {
            self.skip_block_ticks();
        } else {
            self.simulate();
        }
        autosave
    }

    fn simulate(&mut self) {
        self.tick_portals();
        self.push_carts();
        self.tick_boats();
        self.find_touching();
        self.shut_lost_lids();
        self.tick_blocks();
        self.tick_dispensers();
        self.tick_structure_signals();
        self.tick_block_entities();
        self.tick_detectors();
        self.tick_spawning();
        self.tick_wounds();
        self.tick_mob_effects();
        self.tick_leashes();
        self.tick_hunting();
        self.tick_anger();
        self.tick_native_mobs();
        self.tick_life();
        self.tick_living();
        self.tick_drops();
        self.tick_mob_pickup();
        self.tick_lightning();
        self.tick_projectiles();
        self.tick_hoppers();
        self.count_time();
        self.tick_contacts();
        self.tick_sunburn();
        self.tick_environment();
        self.tick_status_effects();
        self.tick_hunger();
        self.tick_flight();
        self.tick_rest();
        self.tick_spread();
        self.tick_compasses();
        self.tick_advancements();
    }

    /// Paths and sensors, which answer about the world after its changes.
    pub(super) fn tick_senses(&mut self) {
        self.tick_paths();
        self.tick_sensors();
    }
}
