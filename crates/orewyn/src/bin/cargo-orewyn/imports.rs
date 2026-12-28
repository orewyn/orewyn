//! Checks the component against its manifest: every import needs a
//! permission or a declared contract. The host refuses the plugin
//! otherwise, so `cargo orewyn build` says so first.

use anyhow::{Result, bail};
use orewyn::plugin::Manifest;
use orewyn::plugin::host_contracts::{CLUSTER, HOST_CONTRACTS};
use wasmparser::{Chunk, Parser, Payload};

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
        if name.starts_with("orewyn:") || name.starts_with("host:types/") {
            continue;
        }
        if name == CLUSTER {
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
