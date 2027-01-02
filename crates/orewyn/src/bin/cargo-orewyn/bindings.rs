//! The bindings of a plugin that has its own WIT
//! ([ADR-0071](../../../docs/adr/ADR-0071-plugin-defined-contracts-and-where-bindings-go.md)).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use orewyn::plugin::Manifest;
use orewyn::tools::witgen::plugin::{PluginWorld, bindings};

use crate::project::Crate;

/// The permissions that need the world plugin world.
const WORLD_AWARE: &[&str] = &[
    "host:worlds/read",
    "host:worlds/manage",
    "host:players/read",
    "host:players/message",
    "host:chat/moderate",
    "host:players/state",
    "host:players/change",
    "host:players/nickname",
    "host:players/skin",
    "host:schedule/timers",
    "host:commands/run",
    "host:tests/run",
    "host:clients/read",
    "host:clients/manage",
    "host:settings/read",
    "host:settings/write",
    "host:display/write",
    "host:dialogs/write",
    "host:resource-packs/write",
    "host:menus/write",
    "host:inventory/read",
    "host:inventory/write",
    "host:maps/write",
    "host:npcs/write",
    "host:entities/read",
    "host:entities/write",
    "host:entities/any",
    "host:nbt/read",
    "host:nbt/write",
    "host:nbt/player-read",
    "host:nbt/player-write",
    "host:blocks/read",
    "host:blocks/write",
    "host:loot/write",
    "host:recipes/write",
    "host:recipes/read",
    "host:advancements/read",
    "host:advancements/write",
    "host:progress/read",
    "host:progress/write",
    "host:registry/read",
    "host:cache/use",
    "host:vanilla-data/read",
    "host:old-chunks/read",
    "host:data-packs/read",
    "host:templates/write",
    "host:access/read",
    "host:access/write",
    "host:permissions/read",
    "host:permissions/write",
    "host:saved-worlds/manage",
    "host:saved-worlds/delete",
    "host:storage/write",
    "host:database/use",
    "host:structures/read",
    "host:images/render",
    "host:jobs/run",
    "host:profiles/read",
    "host:paths/find",
    "host:sensors/read",
    "host:vibrations/read",
    "host:vibrations/write",
    "host:mobs/ground",
    "host:rays/read",
    "host:http/serve",
    "host:http/send",
    "host:instance/read",
    "host:instance/manage",
    "host:instance/operate",
    "host:instance/backups",
    "host:instance/pregeneration",
    "host:instance/profiler",
    "host:views/read",
    "host:data/read",
    "host:data/write",
    "host:placeholders/read",
    "host:placeholders/write",
    "host:scoreboard/read",
    "host:scoreboard/write",
];

/// The platform world whose imports and exports the crate needs.
pub fn base_world(manifests: &[Manifest], stateful: bool) -> &'static str {
    let wants = |p: &str| manifests.iter().any(|m| m.permissions.request.contains(p));
    if wants("host:blocks/behaviour") || manifests.iter().any(|m| !m.crafting.is_empty()) {
        "block-plugin"
    } else if stateful {
        "stateful-world-plugin"
    } else if WORLD_AWARE.iter().any(|p| wants(p))
        || manifests
            .iter()
            .any(|m| !m.permissions.cluster_services.is_empty())
    {
        "world-plugin"
    } else if wants("host:log/write") || wants("host:telemetry/write") {
        "logging-plugin"
    } else {
        "plugin"
    }
}

/// Environment variables for the cargo build, when the crate has its own WIT:
/// writes `target/orewyn/bindings/<crate>/world.rs` and names its folder.
pub fn environment(krate: &Crate, manifests: &[Manifest]) -> Result<Vec<(&'static str, String)>> {
    let own = krate.dir.join("wit");
    let mut dirs = krate.wit.clone();
    if own.exists() {
        dirs.insert(0, own);
    }
    // A plugin that provides or calls a contract of the platform (an engine contract)
    // needs bindings too, although it has no WIT of its own.
    let uses_platform = manifests.iter().any(|m| {
        m.provides
            .keys()
            .chain(m.requires.keys())
            .chain(m.optional.keys())
            .any(|c| !is_host(c))
    });
    if dirs.is_empty() && !uses_platform {
        return Ok(Vec::new());
    }
    let Some(platform) = &krate.platform_wit else {
        bail!(
            "{} has WIT but depends on no orewyn-sdk to take the platform's WIT from",
            krate.name
        );
    };
    let (mut imports, mut exports) = (BTreeSet::new(), BTreeSet::new());
    for m in manifests {
        let required = m.requires.keys().chain(m.optional.keys());
        imports.extend(required.filter(|c| !is_host(c)).cloned());
        exports.extend(m.provides.keys().cloned());
    }
    // A contract that the crate both provides and requires is a cycle the host refuses.
    imports.retain(|c| !exports.contains(c));
    let base = base_world(manifests, krate.stateful);
    let spec = PluginWorld {
        platform,
        wit: &dirs,
        base,
        imports: &imports.into_iter().collect::<Vec<_>>(),
        exports: &exports.into_iter().collect::<Vec<_>>(),
    };
    let text =
        bindings(&spec, "orewyn::world").with_context(|| format!("the WIT of {}", krate.name))?;
    let out = krate.target.join("orewyn/bindings").join(&krate.name);
    fs::create_dir_all(&out)?;
    write_changed(&out.join("world.rs"), &text)?;
    Ok(vec![
        ("OREWYN_BINDINGS", out.display().to_string()),
        ("OREWYN_BASE_WORLD", base.to_owned()),
    ])
}

/// Leaves a file that already holds `text` alone: cargo compiles the SDK and the
/// plugin again when the file is newer than their last build.
fn write_changed(path: &Path, text: &str) -> Result<()> {
    if fs::read_to_string(path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    fs::write(path, text).with_context(|| format!("writing {}", path.display()))
}

fn is_host(contract: &str) -> bool {
    contract.starts_with("host:")
}
