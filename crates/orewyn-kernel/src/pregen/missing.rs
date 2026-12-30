//! The chunks that a run could not make, which its progress names.

use orewyn_shared::world::ChunkPos;

/// The chunks that are named.
const MAX_NAMED: usize = 20;

#[derive(Debug, Default)]
pub(super) struct Missing {
    count: u64,
    first: Vec<ChunkPos>,
}

impl Missing {
    pub(super) fn add(&mut self, chunk: ChunkPos) {
        self.count += 1;
        if self.first.len() < MAX_NAMED {
            self.first.push(chunk);
        }
    }

    pub(super) const fn count(&self) -> u64 {
        self.count
    }

    /// Appends them to the progress of the run.
    pub(super) fn tell(&self, out: &mut String) {
        if self.count == 0 {
            return;
        }
        let names: Vec<String> = self
            .first
            .iter()
            .map(|c| format!("{} {}", c.x, c.z))
            .collect();
        let more = if self.count > names.len() as u64 {
            " and more"
        } else {
            ""
        };
        *out = format!(
            "{out}, {} chunks could not be made: {}{more}",
            self.count,
            names.join(", ")
        );
    }
}
