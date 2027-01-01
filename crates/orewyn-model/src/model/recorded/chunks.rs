//! The chunk steps that a recording notes.

use serde::{Deserialize, Serialize};

/// The generation and lighting steps of one world, by the position of their chunks: what one
/// tick did, or one round between two ticks.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct ChunkJobs {
    /// The steps that were handed out, in order. They read the chunks as they were then.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub handed_out: Vec<(i32, i32)>,
    /// The finished steps whose results were applied.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub taken_in: Vec<(i32, i32)>,
    /// The batches of chunks whose writes the tick took back
    /// ([ADR-2953](../../../../../docs/adr/ADR-2953-chunks-are-saved-beside-the-ticks.md)).
    #[serde(skip_serializing_if = "is_zero")]
    pub written: u32,
    /// The stored chunks whose reads were applied, as ADR-3231 decides.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub loaded: Vec<(i32, i32)>,
    /// The chunks whose packed form the tick took in, as ADR-3367 decides.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub packed: Vec<(i32, i32)>,
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
const fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl ChunkJobs {
    /// Whether none of these was done.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        let steps = self.handed_out.is_empty() && self.taken_in.is_empty();
        let beside = self.loaded.is_empty() && self.packed.is_empty();
        steps && self.written == 0 && beside
    }
}
