//! Deterministic replay: record what the kernel takes from the edge, run the
//! same ticks again with no network and compare what the kernel sends back
//! ([ADR 0059](../../../docs/adr/0059-the-replay-boundary-at-the-kernels-input.md)).
//!
//! Every tick is one [`TickRecord`]: the inputs the tick drained and a
//! digest of the outputs it produced. The file format is in [`file`]
//! ([ADR 0060](../../../docs/adr/0060-the-replay-file-format.md)).

pub mod clock;
pub mod file;
mod hex_bytes;
mod recorder;
mod rewrite;
mod stepper;
mod tap;

pub use file::{
    ChunkJobs, Header, ReloadFile, ReloadRecord, ReplayError, ReplayFile, TickRecord, read,
    write_header,
};
pub use recorder::{MemorySink, Recorder, RecordingRequest};
pub use rewrite::rewrite;
pub use stepper::Stepper;
pub(crate) use tap::Tap;
