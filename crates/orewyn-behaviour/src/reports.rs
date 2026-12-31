//! `reports/behaviour.json`, as far as the block rules and the items read it. Its tables are
//! plain data, which the instance keeps in its prepared data file
//! ([ADR-2971](../../../docs/adr/ADR-2971-vanilla-tables-are-kept-in-a-prepared-binary-file.md)).

mod behaviour;
mod row;

pub use behaviour::{BehaviourTable, PickTable};
pub use row::Row;
