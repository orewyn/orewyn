//! What an instance would refuse of the registry files of a package, for
//! `cargo orewyn build`.

use std::collections::BTreeMap;
use std::path::Path;

use crate::instance::vanilla;
use crate::plugin::host::Declared;
use crate::plugin::{Manifest, REGISTRY_WRITE};

/// The first file that is wrong of each plugin of `manifests`, as `<plugin>: <file>: <why>`,
/// checked against the vanilla data of `data_dir`.
///
/// # Errors
///
/// The vanilla data cannot be read.
pub fn check_plugin_data(data_dir: &Path, manifests: &[Manifest]) -> anyhow::Result<Vec<String>> {
    let declared: BTreeMap<_, _> = manifests
        .iter()
        .filter(|m| !m.data.is_empty())
        .map(|m| {
            let declared = Declared {
                files: m.data.clone(),
                may_add: m.permissions.request.contains(REGISTRY_WRITE),
            };
            (m.id.clone(), declared)
        })
        .collect();
    let problems = vanilla::check(data_dir, &declared)?;
    Ok(problems
        .into_iter()
        .map(|(plugin, (file, why))| format!("{plugin}: {file}: {why}"))
        .collect())
}
