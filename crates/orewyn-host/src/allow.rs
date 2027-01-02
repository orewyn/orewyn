//! Whether a component may import an interface with these functions.

use crate::plugin::Manifest;
use crate::plugin::contracts::declares;
use crate::plugin::contracts::generated::CONTRACTS;
use crate::plugin::host::host_api::{self, HOST_CONTRACTS};
use crate::plugin::host::host_level;

pub(super) fn allow(
    manifest: &Manifest,
    contract: &str,
    version: &str,
    import: &str,
    functions: &[&str],
) -> Result<(), String> {
    if contract == host_api::LEVEL {
        return level(manifest, version, import, functions);
    }
    let known = CONTRACTS.iter().find(|c| c.id == contract);
    let Some(known) = known else {
        // A contract that another plugin defines: the manifest must name it,
        // and the dependency graph has checked that a plugin provides it.
        if manifest.requires.contains_key(contract) || manifest.optional.contains_key(contract) {
            return Ok(());
        }
        return Err(format!(
            "it imports `{import}`, which the host does not offer and the manifest neither requires nor lists as optional"
        ));
    };
    if !version.is_empty() && known.version != version {
        return Err(format!(
            "it imports `{import}` but the host has {contract}@{}",
            known.version
        ));
    }
    if let Some(function) = functions.iter().find(|f| !declares(contract, f)) {
        return Err(format!(
            "it imports `{import}` with the function `{function}`, which {contract} does not have"
        ));
    }
    if let Some((_, permission)) = HOST_CONTRACTS.iter().find(|(c, _)| *c == contract) {
        if manifest.permissions.request.contains(*permission) {
            return Ok(());
        }
        return Err(format!(
            "it imports `{import}` but the manifest does not ask for the permission `{permission}`"
        ));
    }
    if contract == host_api::CLUSTER {
        if !manifest.permissions.cluster_services.is_empty() {
            return Ok(());
        }
        return Err(format!(
            "it imports `{import}` but the manifest lists no permissions.cluster-services"
        ));
    }
    if manifest.requires.contains_key(contract) || manifest.optional.contains_key(contract) {
        return Ok(());
    }
    Err(format!(
        "it imports `{import}` but the manifest neither requires nor lists it as optional"
    ))
}

/// `host:blocks/level` has no contract trait, so the linker answers for it by hand.
fn level(
    manifest: &Manifest,
    version: &str,
    import: &str,
    functions: &[&str],
) -> Result<(), String> {
    if version != host_level::VERSION {
        return Err(format!(
            "it imports `{import}` but the host has {}@{}",
            host_api::LEVEL,
            host_level::VERSION
        ));
    }
    if let Some(function) = functions
        .iter()
        .find(|f| !host_level::FUNCTIONS.contains(f))
    {
        return Err(format!(
            "it imports `{import}` with the function `{function}`, which {} does not have",
            host_api::LEVEL
        ));
    }
    // The containers are items and the mobs are entities, which their own permissions cover.
    let of_others = [
        ("container", "host:inventory/read"),
        ("set-container", "host:inventory/write"),
        ("count-entities", "host:entities/read"),
        ("entities-on", "host:entities/read"),
        ("spawn-natural", "host:entities/write"),
        ("ask-mob-tool", "host:entities/any"),
    ];
    let others = of_others.iter().filter(|p| functions.contains(&p.0));
    for needs in std::iter::once("host:blocks/behaviour").chain(others.map(|p| p.1)) {
        if !manifest.permissions.request.contains(needs) {
            return Err(format!(
                "it imports `{import}` but the manifest does not ask for the permission `{needs}`"
            ));
        }
    }
    Ok(())
}
