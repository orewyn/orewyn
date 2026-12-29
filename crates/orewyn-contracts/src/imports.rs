//! Checks a component against its manifests: every import needs a permission
//! or a declared contract. The host refuses the plugin otherwise, so
//! `cargo orewyn build` and `cargo xtask plugins` say so first.

use wasmparser::{Chunk, Parser, Payload};

use crate::plugin::error::ManifestError;
use crate::plugin::host_contracts::{CLUSTER, HOST_CONTRACTS};
use crate::plugin::manifest::Manifest;

/// What each manifest of a package does not ask for of the imports of its one
/// component, each problem with the fix. Empty when the host grants every import.
///
/// # Errors
///
/// Fails if `wasm` is not a whole WebAssembly component.
pub fn import_problems(wasm: &[u8], manifests: &[Manifest]) -> Result<Vec<String>, ManifestError> {
    let names = imported(wasm)?;
    Ok(manifests.iter().flat_map(|m| problems(m, &names)).collect())
}

/// The interfaces that the component imports, without versions.
fn imported(wasm: &[u8]) -> Result<Vec<String>, ManifestError> {
    let broken = |e: wasmparser::BinaryReaderError| ManifestError::Wasm(e.to_string());
    let mut names = Vec::new();
    let mut parser = Parser::new(0);
    let mut offset = 0usize;
    loop {
        let rest = wasm.get(offset..).unwrap_or_default();
        let Chunk::Parsed { consumed, payload } = parser.parse(rest, true).map_err(broken)? else {
            return Err(ManifestError::Wasm("the component is truncated".to_owned()));
        };
        offset += consumed;
        match payload {
            Payload::ComponentImportSection(reader) => {
                for import in reader {
                    let name = import.map_err(broken)?.name.name;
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
fn problems(manifest: &Manifest, imports: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for name in imports {
        // Interfaces of types only carry no calls and need no grant.
        if name.starts_with("orewyn:") || name.starts_with("host:types/") {
            continue;
        }
        if name == CLUSTER {
            if manifest.permissions.cluster_services.is_empty() {
                out.push(format!(
                    "{}: the component imports `{name}`, but its manifest lists no contract in [permissions] cluster-services; add the contracts that it calls",
                    manifest.id
                ));
            }
        } else if let Some((_, permission)) = HOST_CONTRACTS.iter().find(|(c, _)| c == name) {
            if !manifest.permissions.request.contains(*permission) {
                out.push(format!(
                    "{}: the component imports `{name}`, but its manifest does not ask for the permission `{permission}`; add it to [permissions] request",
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
                "{}: the component imports `{name}`, but its manifest neither requires it nor lists it as optional; add it to [plugin.requires]",
                manifest.id
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_manifest_of_a_package_asks_for_what_the_component_imports() {
        let wasm = wat::parse_str(
            r#"(component (import "host:players/state@0.3.0" (instance))
                          (import "orewyn:types/common@0.1.0" (instance)))"#,
        )
        .unwrap();
        let manifest = |id: &str, request: &str| {
            Manifest::parse(&format!(
                "id = \"{id}\"\nversion = \"0.1.0\"\nroles = [\"game\"]\n\
                 [permissions]\nrequest = [{request}]\n"
            ))
            .unwrap()
        };
        let asks = manifest("test:asks", "\"host:players/state\"");
        assert_eq!(
            import_problems(&wasm, std::slice::from_ref(&asks)).unwrap(),
            [""; 0]
        );
        let found = import_problems(&wasm, &[asks, manifest("test:silent", "")]).unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("test:silent: ") && found[0].contains("host:players/state"));
    }
}
