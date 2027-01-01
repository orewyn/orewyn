//! The chunks of every world between two ticks.

use crate::kernel::replay::ChunkJobs;
use crate::kernel::tick::State;
use crate::model::Input;

impl State {
    /// Takes in what the threads beside the ticks have finished and hands out what that made
    /// ready. A replay passes the world and what the recording did in it. Nothing that
    /// changed is published here: the next tick reports it.
    pub(crate) fn take_in_chunks(&mut self, recorded: Option<(String, ChunkJobs)>) {
        match recorded {
            Some((world, jobs)) => self.take_in_world(world, Some(jobs)),
            None => {
                let worlds: Vec<String> = self.chunks.keys().cloned().collect();
                for world in worlds {
                    self.take_in_world(world, None);
                }
            }
        }
    }

    fn take_in_world(&mut self, world: String, recorded: Option<ChunkJobs>) {
        let Some(chunks) = self.chunks.get_mut(&world) else {
            return;
        };
        let jobs = chunks.advance_between(&self.pool, recorded);
        if jobs.is_empty() {
            return;
        }
        // As a tick does after it applied reads.
        self.take_up_entities(&world);
        let jobs = Box::new(jobs);
        self.note(|| Input::ChunkSteps { world, jobs });
    }
}
