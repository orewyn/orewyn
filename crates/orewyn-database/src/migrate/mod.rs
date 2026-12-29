//! Migrations. Every instance that shares the database runs this at start, so
//! one of them holds a lock while it applies them, and the others then find
//! nothing to do ([ADR-0172](../../../../../docs/adr/ADR-0172-plugin-migrations.md)).

mod plan;
mod run;

pub(crate) use run::migrate;
