//! The `orewyn:manifest` custom section of a package.
//!
//! A package is one WebAssembly component. Its section holds one or more
//! manifests, each a TOML document, separated by a line that holds only
//! `---`. A native plugin passes the same text to `Manifest::parse`.
//!
//! The commands of a plugin are not in the manifest: each `#[orewyn::command]`
//! method leaves a line of JSON in the `orewyn:commands` section of the module
//! inside the component ([ADR-0187](../../../docs/adr/ADR-0187-commands-are-declared-in-code.md)).
//! The events of a `#[orewyn::moderate]` method come the same way, in `orewyn:subscriptions`.

use std::collections::BTreeSet;

use orewyn_model::wire::write_len;
use serde::de::DeserializeOwned;
use wasmparser::{Parser, Payload};

use crate::plugin::data::{DATA_SECTION, DataFiles, add_data, files_from_section};
use crate::plugin::error::ManifestError;
use crate::plugin::manifest::{CodeCommand, CodeSubscription, Manifest, declare, subscribe};

/// The name of the custom section.
pub const MANIFEST_SECTION: &str = "orewyn:manifest";
/// The name of the custom section of the commands.
pub const COMMANDS_SECTION: &str = "orewyn:commands";
/// The name of the custom section of the events that the code subscribes to.
pub const SUBSCRIPTIONS_SECTION: &str = "orewyn:subscriptions";
/// The line that separates manifests in a section.
pub const SEPARATOR: &str = "---";
/// The most manifests in one package.
const MAX_MANIFESTS: usize = 256;
/// The longest section, in bytes.
const MAX_SECTION: usize = 1024 * 1024;

/// Reads the manifests out of a WebAssembly component or module.
///
/// # Errors
///
/// Fails if the bytes are not WebAssembly, the section is missing, or a
/// manifest is not valid.
pub fn manifests_from_wasm(bytes: &[u8]) -> Result<Vec<Manifest>, ManifestError> {
    let mut sections = Vec::new();
    let mut commands = Vec::new();
    let mut subscriptions = Vec::new();
    let mut data = DataFiles::new();
    // How deep the parser is in nested modules and components.
    let mut depth = 0u32;
    for payload in Parser::new(0).parse_all(bytes) {
        match payload.map_err(|e| ManifestError::Wasm(e.to_string()))? {
            // Only the outer manifest section counts.
            Payload::CustomSection(s) if depth == 0 && s.name() == MANIFEST_SECTION => {
                sections.push(s.data().to_vec());
            }
            Payload::CustomSection(s) if depth == 0 && s.name() == DATA_SECTION => {
                // One section only, or its limits would not limit a package.
                if !data.is_empty() {
                    return Err(ManifestError::Data("there are two of them".into()));
                }
                data = files_from_section(s.data())?;
            }
            Payload::CustomSection(s) if s.name() == COMMANDS_SECTION => {
                commands.extend_from_slice(s.data());
            }
            Payload::CustomSection(s) if s.name() == SUBSCRIPTIONS_SECTION => {
                subscriptions.extend_from_slice(s.data());
            }
            Payload::ModuleSection { .. } | Payload::ComponentSection { .. } => depth += 1,
            Payload::End(_) => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    if sections.is_empty() {
        return Err(ManifestError::NoSection);
    }
    let mut all = Vec::new();
    for s in &sections {
        all.extend(manifests_from_section(s)?);
    }
    no_duplicates(&all)?;
    add_commands(&mut all, &commands)?;
    add_subscriptions(&mut all, &subscriptions)?;
    add_data(&mut all, data);
    Ok(all)
}

/// Gives each manifest the commands that its code declares.
fn add_commands(all: &mut [Manifest], data: &[u8]) -> Result<(), ManifestError> {
    for command in lines::<CodeCommand>(COMMANDS_SECTION, data)? {
        declare(owner(all, &command.plugin, "declares a command")?, &command)?;
    }
    Ok(())
}

/// Gives each manifest the subscriptions that its code declares.
fn add_subscriptions(all: &mut [Manifest], data: &[u8]) -> Result<(), ManifestError> {
    for line in lines::<CodeSubscription>(SUBSCRIPTIONS_SECTION, data)? {
        subscribe(owner(all, &line.plugin, "handles typed text")?, &line)?;
    }
    Ok(())
}

/// The lines of JSON of a section that the code of the plugins left.
fn lines<T: DeserializeOwned>(section: &str, data: &[u8]) -> Result<Vec<T>, ManifestError> {
    if data.len() > MAX_SECTION {
        return Err(ManifestError::Wasm(format!(
            "the `{section}` section is longer than {MAX_SECTION} bytes"
        )));
    }
    data.split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
        .map(|line| {
            serde_json::from_slice(line)
                .map_err(|e| ManifestError::Wasm(format!("a line of `{section}`: {e}")))
        })
        .collect()
}

/// The manifest of the plugin whose code left a line.
fn owner<'a>(
    all: &'a mut [Manifest],
    plugin: &str,
    what: &str,
) -> Result<&'a mut Manifest, ManifestError> {
    all.iter_mut()
        .find(|m| m.id.to_string() == plugin)
        .ok_or_else(|| ManifestError::Invalid {
            plugin: plugin.to_owned(),
            reason: format!("it {what} and has no manifest"),
        })
}

/// Reads the manifests in the text of a section.
///
/// # Errors
///
/// Fails if the section is too long, not UTF-8, or a manifest is not valid.
pub fn manifests_from_section(data: &[u8]) -> Result<Vec<Manifest>, ManifestError> {
    if data.len() > MAX_SECTION {
        return Err(ManifestError::Toml(format!(
            "the section is {} bytes; the limit is {MAX_SECTION}",
            data.len()
        )));
    }
    let text = std::str::from_utf8(data).map_err(|e| ManifestError::Toml(e.to_string()))?;
    let mut docs: Vec<String> = vec![String::new()];
    for line in text.lines() {
        if line.trim_end() == SEPARATOR {
            docs.push(String::new());
        } else if let Some(last) = docs.last_mut() {
            last.push_str(line);
            last.push('\n');
        }
    }
    docs.retain(|d| !d.trim().is_empty());
    if docs.len() > MAX_MANIFESTS {
        return Err(ManifestError::Toml(format!(
            "{} manifests in one package; the limit is {MAX_MANIFESTS}",
            docs.len()
        )));
    }
    let manifests = docs
        .iter()
        .map(|d| Manifest::parse(d))
        .collect::<Result<Vec<_>, _>>()?;
    no_duplicates(&manifests)?;
    Ok(manifests)
}

fn no_duplicates(all: &[Manifest]) -> Result<(), ManifestError> {
    let mut seen = BTreeSet::new();
    match all.iter().find(|m| !seen.insert(&m.id)) {
        Some(m) => Err(ManifestError::Duplicate(m.id.clone())),
        None => Ok(()),
    }
}

/// Adds the `orewyn:manifest` custom section to a WebAssembly file. This is
/// how a package gets its manifests: a custom section at the end of the
/// file is valid for a module and for a component.
#[must_use]
pub fn wasm_with_manifests(wasm: &[u8], manifests: &str) -> Vec<u8> {
    with_section(wasm, MANIFEST_SECTION, manifests.as_bytes())
}

/// `wasm` with one more custom section at its end.
pub(crate) fn with_section(wasm: &[u8], name: &str, data: &[u8]) -> Vec<u8> {
    let mut payload = Vec::new();
    write_len(&mut payload, name.len());
    payload.extend_from_slice(name.as_bytes());
    payload.extend_from_slice(data);
    let mut out = wasm.to_vec();
    out.push(0); // custom section
    write_len(&mut out, payload.len());
    out.extend_from_slice(&payload);
    out
}
