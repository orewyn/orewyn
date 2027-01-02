//! What plugins ask of the instance, and what they read of it
//! ([ADR-3417](../../../../docs/adr/ADR-3417-plugins-operate-the-instance-through-published-state.md)).

use std::sync::Arc;

use crate::kernel::profiler::Profiler;
use crate::kernel::tick::State;
use crate::kernel::ticking::TickChange;
use crate::model::operations::{Backups, Operations};
use crate::model::pregen::{Area, MAX_RADIUS};

/// A change of the instance that a plugin asks for.
#[derive(Debug, Clone)]
pub enum InstanceOp {
    /// The tick rate, a freeze, a step or a sprint.
    Ticks(TickChange),
    /// A backup now.
    Backup,
    /// A pre-generation run of a world.
    Pregenerate {
        /// The ID of the world.
        world: String,
        /// The chunks that it covers.
        area: StartArea,
    },
    /// Pauses the run of a world.
    Pause(String),
    /// Resumes it.
    Resume(String),
    /// Cancels it.
    Cancel(String),
    /// Starts the profiler.
    StartProfiler,
    /// Stops it and publishes its report.
    StopProfiler,
    /// Stops the instance.
    Stop,
    /// Saves everything, for the request with this number.
    Save(u64),
    /// Whether the worlds are saved between ticks.
    Autosave(bool),
    /// The minutes after which an idle player is kicked; 0 kicks none.
    IdleTimeout(u32),
}

/// What a plugin names as the area of a run.
#[derive(Debug, Clone, Copy)]
pub enum StartArea {
    /// The square around the spawn that reaches this many blocks.
    AroundSpawn(u32),
    /// The square around a column.
    Around {
        /// Its x.
        x: f64,
        /// Its z.
        z: f64,
        /// How many blocks the square reaches.
        radius: u32,
    },
    /// What the world border holds.
    Border,
}

impl State {
    /// Applies one. A change that no longer fits the state does nothing: the plugin was told
    /// by what it read, which is a tick old.
    pub(crate) fn operate_asked(&mut self, op: InstanceOp) {
        let done = match op {
            InstanceOp::Ticks(change) => return self.change_ticks(change),
            op @ (InstanceOp::Stop | InstanceOp::Autosave(_) | InstanceOp::IdleTimeout(_)) => {
                return self.run_instance(&op);
            }
            // `apply_asked` collects the saves, so that one serves all.
            InstanceOp::Save(_) => return,
            InstanceOp::Backup => return self.ask_backup(),
            InstanceOp::Pregenerate { world, area } => self
                .area_of(&world, area)
                .and_then(|area| self.start_pregeneration(&world, area)),
            InstanceOp::Pause(world) => self.pause_pregeneration(&world),
            InstanceOp::Resume(world) => self.resume_pregeneration(&world),
            InstanceOp::Cancel(world) => self.cancel_pregeneration(&world),
            InstanceOp::StartProfiler => {
                self.start_profiler();
                return;
            }
            InstanceOp::StopProfiler => {
                self.stop_profiler();
                return;
            }
        };
        match done {
            Ok(said) => tracing::info!(target: "orewyn::console", "{said}"),
            Err(why) => {
                tracing::warn!(exception.message = %why, "a pre-generation was not changed");
            }
        }
    }

    pub(crate) fn area_of(&mut self, world: &str, area: StartArea) -> Result<Area, String> {
        if self.worlds.row(world).is_none() {
            return Err(format!("Unknown world {world}"));
        }
        if let StartArea::AroundSpawn(radius) | StartArea::Around { radius, .. } = area
            && !(1..=MAX_RADIUS).contains(&radius)
        {
            return Err(format!("The radius is 1 to {MAX_RADIUS} blocks"));
        }
        Ok(match area {
            StartArea::AroundSpawn(radius) => {
                let (x, z) = self.spawn_column(world);
                crate::kernel::pregen::control::square(x, z, radius)
            }
            StartArea::Around { x, z, radius } => {
                crate::kernel::pregen::control::square(x, z, radius)
            }
            StartArea::Border => self.border_area(world)?,
        })
    }

    fn ask_backup(&mut self) {
        let store = self.commands.backups.as_ref();
        if self.health.backups.busy() {
            return;
        }
        match store.map(|s| s.is_empty()) {
            Some(false) => self.health.backups.ask(None),
            Some(true) => {
                let why = "Nothing is saved, so there is nothing to back up";
                self.backup_done(None, Err(why.to_owned()));
            }
            None => {}
        }
    }

    /// Whether it started: `false` when it runs already.
    pub(crate) fn start_profiler(&mut self) -> bool {
        let off = self.diagnostics.profiler.is_none();
        if off {
            self.diagnostics.profiler = Some(Profiler::new(self.tick));
        }
        off
    }

    /// Ends the run and keeps its report; `None` when none runs.
    pub(crate) fn stop_profiler(&mut self) -> Option<Arc<crate::model::operations::Profile>> {
        let run = self.diagnostics.profiler.take()?;
        let report = Arc::new(run.report(self.tick, &mut self.slots));
        self.diagnostics.profile = Some(Arc::clone(&report));
        Some(report)
    }

    /// What plugins read in this tick: the state now, or what a replay recorded.
    pub(crate) fn published_operations(&mut self) -> Operations {
        let operations = match &self.tick_times.operations {
            Some(recorded) => recorded.clone(),
            None => self.operations(),
        };
        self.note_operations(&operations);
        operations
    }

    fn operations(&mut self) -> Operations {
        let runs = self.pregeneration.all.iter();
        let runs = runs.map(|(world, active)| active.row(world));
        let savable = self.chunks.iter().filter(|(_, c)| c.keeps_generated());
        let mut savable: Vec<String> = savable.map(|(world, _)| world.clone()).collect();
        savable.sort_unstable();
        Operations {
            savable,
            runs: runs.collect(),
            backups: self.backup_state(),
            profiling: self.diagnostics.profiler.is_some(),
            profile: self.diagnostics.profile.clone(),
        }
    }

    fn backup_state(&mut self) -> Backups {
        let Some(store) = &self.commands.backups else {
            return Backups::default();
        };
        let held = &mut self.health.backups;
        let names = held.names.get_or_insert_with(|| {
            Arc::from(store.list().unwrap_or_else(|why| {
                tracing::warn!(exception.message = %why, "the backups cannot be read");
                Vec::new()
            }))
        });
        Backups {
            names: Arc::clone(names),
            available: true,
            running: held.busy(),
            ended: held.ended,
            last: held.last.clone(),
        }
    }
}
