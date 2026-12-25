//! Chunk loading for one world: tickets, statuses, pool jobs, unloading and saving
//! ([worlds design](../../../../docs/design/worlds.md)).
//!
//! The kernel owns the chunks of a world in a [`WorldChunks`]. Players hold tickets (a square of
//! `view-distance` chunks around them); a ticketed chunk is taken to `full` through the steps that
//! the generator's plan gives, and the lighting provider. Generation, lighting, loading and saving
//! run as jobs on the pool; their results are applied at the end of the tick in chunk position
//! order, so the chunks are the same on one worker and on sixteen.

mod block_entities;
mod circuits;
mod copy;
mod data;
mod daylight;
mod edit;
mod entities;
mod entry;
mod export;
mod factory;
mod heights;
mod held;
mod jobs;
mod kept;
mod load;
mod placed;
mod plan;
mod points;
mod portals;
mod pregen;
mod providers;
mod read;
mod relight;
mod rods;
mod save;
mod saved;
mod settings;
mod state;
mod stored;
mod strays;
mod stream;
mod structures;
mod surface;
mod template;
#[cfg(test)]
mod tests;
mod tickets;
mod weather;
mod world;

pub use export::{ExportFormat, ExportJob, Exporter, Region};
pub use factory::{CopyRequest, TemplateWorlds};
pub(crate) use held::Write;
pub(crate) use portals::NETHER_PORTAL;
pub use providers::Providers;
pub(crate) use relight::Relit;
pub use saved::{Record, SavedWorlds, valid_saved_id};
pub use settings::Settings;
pub use state::ChunkWorld;
pub(crate) use state::{Reports, build, chunk_of};
pub(crate) use stream::Stream;
pub use template::{Template, storage_key};
pub use world::{Report, WorldChunks};
