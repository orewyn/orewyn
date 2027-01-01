//! `host:permissions/read`: the named permissions that there are.

use wasmtime::component::{ComponentType, Lift, Lower};

use super::{Id, Import, handle};
use crate::model::permission::NO_LEVEL;
use crate::plugin::host::host_api::failed;

#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct PermissionRow {
    name: String,
    level: Option<u8>,
    description: String,
    plugin: Option<String>,
    pattern: bool,
}

#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct ValuesRow {
    all: bool,
    allowed: Vec<String>,
    denied: Vec<String>,
    #[component(name = "allowed-matching")]
    allowed_matching: Vec<String>,
    #[component(name = "denied-matching")]
    denied_matching: Vec<String>,
}

/// `host:permissions/read`.
pub(super) fn link(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "declared" => import.answer(|call, ()| {
            let (worlds, _) = call.by();
            let declared = worlds.declared_permissions().map_err(failed)?;
            let rows: Vec<PermissionRow> = declared
                .into_iter()
                .map(|(name, pattern, p)| PermissionRow {
                    name,
                    level: (p.level != NO_LEVEL).then_some(p.level),
                    description: p.description,
                    plugin: p.plugin,
                    pattern,
                })
                .collect();
            Ok(rows)
        }),
        "values" => import.answer(|call, (player, expression): (Id, String)| {
            let (worlds, _) = call.by();
            let values = worlds
                .permission_values(handle(player), &expression)
                .map_err(failed)?;
            Ok(ValuesRow {
                all: values.all,
                allowed: values.allowed,
                denied: values.denied,
                allowed_matching: values.allowed_matching,
                denied_matching: values.denied_matching,
            })
        }),
        _ => return None,
    })
}
