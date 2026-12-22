//! Migrations. Every instance that shares the database runs this at start, so
//! one of them holds a lock while it applies them, and the others then find
//! nothing to do ([ADR 0219](../../../docs/adr/0219-plugin-migrations.md)).

mod plan;
mod run;

pub(crate) use run::migrate;
