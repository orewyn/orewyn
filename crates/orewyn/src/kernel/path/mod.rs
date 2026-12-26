//! Pathfinding with vanilla's node types, maluses and A* (the classes
//! `WalkNodeEvaluator`, `SwimNodeEvaluator`, `FlyNodeEvaluator` and
//! `PathFinder` of 26.4.1), as a batched service on the pool
//! ([ADR-0165](../../../../docs/adr/ADR-0165-pathfinding-as-a-batched-service.md)).
//!
//! The world is read through [`PathWorld`]. [`find_path`] runs one search;
//! [`PathService`] queues requests, runs them on the [`crate::kernel::Pool`] under a
//! limit of visited nodes per tick, caches results and returns them in
//! entity-ID order, so the result never depends on the worker count.

mod cache;
mod ctx;
mod fly;
mod kind;
mod map;
mod nodes;
pub(crate) mod query;
mod random;
pub(crate) use random::JavaRandom;
mod request;
mod scratch;
mod search;
mod service;
mod states;
mod swim;
mod table;
mod walk;
mod walk_start;
mod walk_types;
mod world;

pub use kind::{Malus, PathType};
pub use map::MapWorld;
pub use request::{Mode, Mover, Path, PathNode, PathRequest};
pub use scratch::Scratch;
pub use search::find_path;
pub use service::{PathOutcome, PathService, QueueFull};
pub use states::{PathStates, PathStatesError};
pub use world::{PathBlock, PathWorld};
