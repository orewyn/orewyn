//! `host:permissions/read`: the named permissions that there are.

use wasmtime::component::{ComponentType, Lift, Lower};

use super::Import;
use crate::model::permission::NO_LEVEL;
use crate::plugin::host::host_api::failed;

#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct PermissionRow {
    name: String,
    level: Option<u8>,
    description: String,
    plugin: Option<String>,
}

/// `host:permissions/read`.
pub(super) fn link(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "declared" => import.answer(|call, ()| {
            let (worlds, _) = call.by();
            let declared = worlds.declared_permissions().map_err(failed)?;
            let rows: Vec<PermissionRow> = declared
                .into_iter()
                .map(|(name, p)| PermissionRow {
                    name,
                    level: (p.level != NO_LEVEL).then_some(p.level),
                    description: p.description,
                    plugin: p.plugin,
                })
                .collect();
            Ok(rows)
        }),
        _ => return None,
    })
}
