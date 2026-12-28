//! `host:advancements/read`: the tree of advancements of the instance
//! ([ADR-0782](../../../../../../docs/adr/ADR-0782-plugins-list-advancements.md)).

use wasmtime::component::{ComponentType, Lower};

use super::Import;
use crate::model::ListedAdvancement;
use crate::plugin::host::host_api::failed;

#[derive(ComponentType, Lower)]
#[component(record)]
struct WitNode {
    id: String,
    parent: Option<String>,
    criteria: Vec<String>,
}

impl From<ListedAdvancement> for WitNode {
    fn from(node: ListedAdvancement) -> Self {
        Self {
            id: node.id,
            parent: node.parent,
            criteria: node.criteria,
        }
    }
}

/// Defines one function of the contract.
pub(super) fn link(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "all" => import.answer(|call, (): ()| {
            let (worlds, _) = call.by();
            // ponytail: every call copies the whole tree; upgrade path: keep it beside
            // the catalogue until that changes.
            let nodes = worlds.advancements().map_err(failed)?;
            Ok(nodes.into_iter().map(WitNode::from).collect::<Vec<_>>())
        }),
        _ => return None,
    })
}
