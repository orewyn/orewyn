//! Starts, pauses, resumes and cancels runs, for `pregenerate` and for plugins.

use crate::kernel::chunks::{WorldChunks, chunk_of};
use crate::kernel::pregen::Active;
use crate::kernel::tick::State;
use crate::model::pregen::{Area, Run};

/// The farthest block of a world.
pub(crate) const EDGE: f64 = 30_000_000.0;

/// The chunks of the square that reaches `radius` blocks from a column.
pub(crate) fn square(x: f64, z: f64, radius: u32) -> Area {
    let radius = f64::from(radius);
    let low = chunk_of(x - radius, z - radius);
    let high = chunk_of(x + radius, z + radius);
    Area {
        min: (low.x, low.z),
        max: (high.x, high.z),
    }
}

fn not_running(world: &str) -> String {
    format!("{world} is not being pregenerated")
}

impl State {
    /// The column of the spawn of a world.
    pub(crate) fn spawn_column(&self, world: &str) -> (f64, f64) {
        let spawn = self.worlds.row(world).map(|row| row.spawn.into());
        let [x, _, z]: [f64; 3] = spawn.unwrap_or_default();
        (x, z)
    }

    /// The chunks inside the border of a world.
    pub(crate) fn border_area(&mut self, world: &str) -> Result<Area, String> {
        let edge = self.border_of(world).bounds();
        if edge.max_x - edge.min_x > 1_000_000.0 {
            return Err("The world border is too wide: set it first".to_owned());
        }
        let low = chunk_of(edge.min_x, edge.min_z);
        // The east and south edges are outside.
        let high = chunk_of(edge.max_x - 0.5, edge.max_z - 0.5);
        Ok(Area {
            min: (low.x, low.z),
            max: (high.x, high.z),
        })
    }

    pub(crate) fn start_pregeneration(
        &mut self,
        world: &str,
        area: Area,
    ) -> Result<String, String> {
        let kept = self.chunks.get(world);
        if !kept.is_some_and(WorldChunks::keeps_generated) {
            return Err(format!(
                "{world} is not saved, so there is nothing to pregenerate"
            ));
        }
        let running = self.pregeneration.all.get(world);
        if running.is_some_and(|a| !a.finished()) {
            return Err(format!(
                "{world} is being pregenerated already: cancel that run first"
            ));
        }
        let run = Run {
            area,
            saved: 0,
            paused: false,
        };
        let active = Active::new(run, self.events.clock());
        self.pregeneration.all.insert(world.to_owned(), active);
        self.save_runs();
        Ok(format!("Pregenerating {} chunks of {world}", area.count()))
    }

    pub(crate) fn pause_pregeneration(&mut self, world: &str) -> Result<String, String> {
        let none = || not_running(world);
        let active = self.pregeneration.all.get_mut(world).ok_or_else(none)?;
        let chunks = self.chunks.get_mut(world).ok_or_else(none)?;
        if active.run.paused {
            return Err("The run is paused already".to_owned());
        }
        active.withdraw(chunks);
        active.run.paused = true;
        let said = format!("Paused at {}", active.progress());
        self.save_runs();
        Ok(said)
    }

    pub(crate) fn resume_pregeneration(&mut self, world: &str) -> Result<String, String> {
        let active = self.pregeneration.all.get_mut(world);
        let active = active.ok_or_else(|| not_running(world))?;
        if !active.run.paused {
            return Err("The run is not paused".to_owned());
        }
        active.resumed();
        let said = format!("Resumed at {}", active.progress());
        self.save_runs();
        Ok(said)
    }

    pub(crate) fn cancel_pregeneration(&mut self, world: &str) -> Result<String, String> {
        let none = || not_running(world);
        let mut active = self.pregeneration.all.remove(world).ok_or_else(none)?;
        if !active.finished() {
            self.commands
                .access
                .notices()
                .send(vec![active.ended(world, true)]);
        }
        if let Some(chunks) = self.chunks.get_mut(world) {
            active.withdraw(chunks);
        }
        self.save_runs();
        Ok(format!("Cancelled at {}", active.progress()))
    }

    /// Records how far each run is, after its worlds were saved. A run of a world that could
    /// not save every chunk keeps what it last recorded, and a finished one that is recorded
    /// goes.
    pub(crate) fn checkpoint_pregeneration(&mut self) -> Vec<String> {
        if self.pregeneration.all.is_empty() {
            return Vec::new();
        }
        for (world, active) in &mut self.pregeneration.all {
            if self.chunks.get(world).is_some_and(|c| c.unsaved() == 0) {
                active.run.saved = active.done;
            }
        }
        self.pregeneration
            .all
            .retain(|_, a| a.run.saved < a.run.area.count());
        self.save_runs()
    }

    /// Writes the runs, and returns what was not written.
    pub(crate) fn save_runs(&mut self) -> Vec<String> {
        let Some(saved) = &self.commands.pregeneration else {
            return Vec::new();
        };
        let runs = self.pregeneration.all.iter();
        let runs = runs.map(|(w, a)| (w.clone(), a.run)).collect();
        match saved.write(&runs) {
            Ok(()) => Vec::new(),
            Err(e) => {
                tracing::warn!(exception.message = %e, "the pre-generation runs were not saved");
                vec!["the pre-generation runs".to_owned()]
            }
        }
    }
}
