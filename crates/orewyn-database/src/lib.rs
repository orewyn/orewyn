//! The database of the plugins ([ADR-0171](../../../docs/adr/ADR-0171-the-database-is-a-host-service.md)).
//! One [`Database`] serves `SQLite`, `MySQL` or `PostgreSQL`. Each plugin gets a
//! [`Namespace`] (a table prefix and suffix, or a schema of its own) and a
//! queue: its requests run one after another, in the order it sent them.

#![forbid(unsafe_code)]

// The paths that the modules had in `orewyn`.
use orewyn_config as config;
use orewyn_contracts as plugin;
use orewyn_model::model;
use orewyn_storage as storage;
use orewyn_telemetry as telemetry;

mod backend;
mod error;
mod guard;
mod limits;
mod migrate;
mod namespace;
mod plugins;
mod rewrite;
mod service;
mod snapshot;
mod url;

pub use error::Error;
pub use limits::Limits;
pub use namespace::Namespace;
pub use orewyn_shared::world::db::{Migration, Output, Reply, Request, Sql, Statement, Value};
pub use plugins::PluginDb;
pub use service::{Database, Queue};
pub use snapshot::{sqlite_file, sqlite_snapshot};
pub use url::Kind;
