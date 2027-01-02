//! Chunk loading for one world: tickets, statuses, pool jobs, unloading and saving
//! ([worlds design](../../../../docs/design/worlds.md)).
//!
//! The kernel owns the chunks of a world in a [`WorldChunks`]. Players hold tickets (a square of
//! `view-distance` chunks around them); a ticketed chunk is taken to `full` through the steps that
//! the generator's plan gives, and the lighting provider. Generation and lighting run beside the
//! ticks, loading too, and saving on a thread of each world; results are applied in chunk
//! position order, and a step is a pure function of what it reads, so the chunks are the same on
//! one thread and on sixteen.

mod ahead;
mod batches;
mod between;
mod biomes;
mod block_entities;
mod circuits;
mod commit;
mod copy;
mod data;
mod daylight;
mod edit;
mod entities;
mod entry;
mod export;
mod factory;
mod flights;
mod heights;
mod held;
mod inhabited;
mod jobs;
mod kept;
mod leaving;
mod load;
mod loads;
mod near;
mod offtick;
mod packed;
mod parsed;
mod placed;
mod plan;
mod points;
mod portals;
mod pregen;
mod providers;
mod read;
mod ready;
mod relight;
mod retarget;
mod retry;
mod returns;
mod rods;
mod save;
mod saved;
mod settings;
mod shape;
mod simulated;
mod snapshot;
mod state;
mod states;
mod stored;
mod strays;
mod stream;
mod structures;
mod surface;
mod template;
#[cfg(test)]
pub(crate) mod tests;
mod tickets;
mod ticking;
mod tiles;
mod view_distance;
mod viewers;
mod waiting;
mod weather;
mod world;
mod writer;
mod writes;

pub use crate::kernel::ticks::Active as ActiveChunks;
pub use export::{ExportFormat, ExportJob, Exporter, Region};
pub use factory::{CopyRequest, TemplateWorlds};
pub(crate) use held::Write;
pub(crate) use inhabited::Times;
pub use near::Near;
pub(crate) use points::{LOCATE_REACH, Survey};
pub(crate) use portals::NETHER_PORTAL;
pub(crate) use providers::replace;
pub use providers::{Providers, Replaced, Reprovided};
pub(crate) use relight::Relit;
pub use saved::{Record, SavedWorlds, valid_saved_id};
pub use settings::Settings;
pub(crate) use snapshot::Mark;
pub use state::ChunkWorld;
pub(crate) use state::{Reports, build, chunk_of};
pub(crate) use stream::Stream;
pub use template::{Template, storage_key};
pub(crate) use view_distance::Views;
pub use world::{Report, WorldChunks};
pub(crate) use writes::square;
