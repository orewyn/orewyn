//! Checks the component against its manifest: every import needs a
//! permission or a declared contract. The host refuses the plugin
//! otherwise, so `cargo orewyn build` says so first.

use anyhow::{Result, bail};
use orewyn::plugin::Manifest;
use wasmparser::{Chunk, Parser, Payload};

/// Each host contract with the permission that asks for it.
const HOST_CONTRACTS: [(&str, &str); 48] = [
    ("host:log/log", "host:log/write"),
    ("host:worlds/read", "host:worlds/read"),
    ("host:worlds/manage", "host:worlds/manage"),
    ("host:players/message", "host:players/message"),
    ("host:players/state", "host:players/state"),
    ("host:players/change", "host:players/change"),
    ("host:bus/send", "host:bus/send"),
    ("host:schedule/timers", "host:schedule/timers"),
    ("host:clients/read", "host:clients/read"),
    ("host:clients/manage", "host:clients/manage"),
    ("host:settings/read", "host:settings/read"),
    ("host:settings/write", "host:settings/write"),
    ("host:display/write", "host:display/write"),
    ("host:menus/write", "host:menus/write"),
    ("host:dialogs/write", "host:dialogs/write"),
    ("host:resource-packs/write", "host:resource-packs/write"),
    ("host:inventory/read", "host:inventory/read"),
    ("host:inventory/write", "host:inventory/write"),
    ("host:npcs/write", "host:npcs/write"),
    ("host:entities/read", "host:entities/read"),
    ("host:entities/write", "host:entities/write"),
    ("host:blocks/read", "host:blocks/read"),
    ("host:blocks/write", "host:blocks/write"),
    ("host:loot/tables", "host:loot/write"),
    ("host:recipes/edit", "host:recipes/write"),
    ("host:advancements/tree", "host:advancements/write"),
    ("host:progress/read", "host:progress/read"),
    ("host:progress/write", "host:progress/write"),
    ("host:registry/read", "host:registry/read"),
    ("host:templates/write", "host:templates/write"),
    ("host:saved-worlds/manage", "host:saved-worlds/manage"),
    ("host:saved-worlds/delete", "host:saved-worlds/delete"),
    ("host:storage/write", "host:storage/write"),
    ("host:database/query", "host:database/use"),
    ("host:structures/query", "host:structures/read"),
    ("host:images/render", "host:images/render"),
    ("host:jobs/run", "host:jobs/run"),
    ("host:profiles/lookup", "host:profiles/read"),
    ("host:paths/query", "host:paths/find"),
    ("host:sensors/query", "host:sensors/read"),
    ("host:rays/query", "host:rays/read"),
    ("host:http/serve", "host:http/serve"),
    ("host:http/send", "host:http/send"),
    ("host:instance/read", "host:instance/read"),
    ("host:data/read", "host:data/read"),
    ("host:data/write", "host:data/write"),
    ("host:placeholders/read", "host:placeholders/read"),
    ("host:placeholders/write", "host:placeholders/write"),
];

/// The interfaces that the component imports, without versions.
pub fn imported(wasm: &[u8]) -> Result<Vec<String>> {
    let mut names = Vec::new();
    let mut parser = Parser::new(0);
    let mut offset = 0usize;
    loop {
        let rest = wasm.get(offset..).unwrap_or_default();
        let Chunk::Parsed { consumed, payload } = parser.parse(rest, true)? else {
            bail!("the component is truncated");
        };
        offset += consumed;
        match payload {
            Payload::ComponentImportSection(reader) => {
                for import in reader {
                    let name = import?.name.name;
                    names.push(name.split('@').next().unwrap_or(name).to_owned());
                }
            }
            Payload::ModuleSection {
                unchecked_range, ..
            }
            | Payload::ComponentSection {
                unchecked_range, ..
            } => {
                offset = usize::try_from(unchecked_range.end).unwrap_or(usize::MAX);
            }
            Payload::End(_) => break,
            _ => {}
        }
    }
    Ok(names)
}

/// The problems of one plugin, each with the fix.
pub fn problems(manifest: &Manifest, imports: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for name in imports {
        // Interfaces of types only carry no calls and need no grant.
        if name.starts_with("orewyn:") || name == "host:types/handles" {
            continue;
        }
        if name == "host:cluster/services" {
            if manifest.permissions.cluster_services.is_empty() {
                out.push(format!(
                    "{}: the component imports `{name}`, but orewyn.toml lists no contract in [plugin.permissions] cluster-services; add the contracts that it calls",
                    manifest.id
                ));
            }
        } else if let Some((_, permission)) = HOST_CONTRACTS.iter().find(|(c, _)| c == name) {
            if !manifest.permissions.request.contains(*permission) {
                out.push(format!(
                    "{}: the component imports `{name}`, but orewyn.toml does not ask for the permission `{permission}`; add it to [plugin.permissions] request",
                    manifest.id
                ));
            }
        } else if name.starts_with("wasi:") {
            out.push(format!(
                "{}: the component imports `{name}`; a plugin has no WASI. Keep the crate `#![no_std]` and use the SDK",
                manifest.id
            ));
        } else if !manifest.requires.contains_key(name) && !manifest.optional.contains_key(name) {
            out.push(format!(
                "{}: the component imports `{name}`, but orewyn.toml neither requires it nor lists it as optional; add it to [plugin.requires]",
                manifest.id
            ));
        }
    }
    out
}
