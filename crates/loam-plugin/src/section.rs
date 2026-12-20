//! The `loam:manifest` custom section of a package.
//!
//! A package is one WebAssembly component. Its section holds one or more
//! manifests, each a TOML document, separated by a line that holds only
//! `---`. A native foundation passes the same text to `Manifest::parse`.

use wasmparser::{Chunk, Parser, Payload};

use crate::error::ManifestError;
use crate::id::PluginId;
use crate::manifest::Manifest;

/// The name of the custom section.
pub const MANIFEST_SECTION: &str = "loam:manifest";
/// The line that separates manifests in a section.
pub const SEPARATOR: &str = "---";
/// The most manifests in one package.
const MAX_MANIFESTS: usize = 64;
/// The longest section, in bytes.
const MAX_SECTION: usize = 256 * 1024;

/// Reads the manifests out of a WebAssembly component or module.
///
/// # Errors
///
/// Fails if the bytes are not WebAssembly, the section is missing, or a
/// manifest is not valid.
pub fn manifests_from_wasm(bytes: &[u8]) -> Result<Vec<Manifest>, ManifestError> {
    let mut sections = Vec::new();
    let mut parser = Parser::new(0);
    let mut offset = 0usize;
    loop {
        let rest = bytes
            .get(offset..)
            .ok_or_else(|| ManifestError::Wasm("offset past the end".to_owned()))?;
        let chunk = parser
            .parse(rest, true)
            .map_err(|e| ManifestError::Wasm(e.to_string()))?;
        let Chunk::Parsed { consumed, payload } = chunk else {
            return Err(ManifestError::Wasm("truncated file".to_owned()));
        };
        offset = offset.saturating_add(consumed);
        match payload {
            Payload::CustomSection(s) if s.name() == MANIFEST_SECTION => {
                sections.push(s.data().to_vec());
            }
            // Skip nested modules and components: only the outer section counts.
            Payload::ModuleSection {
                unchecked_range, ..
            }
            | Payload::ComponentSection {
                unchecked_range, ..
            } => offset = usize::try_from(unchecked_range.end).unwrap_or(usize::MAX),
            Payload::End(_) => break,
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
    Ok(all)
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
    let mut seen: Vec<&PluginId> = Vec::new();
    for m in all {
        if seen.contains(&&m.id) {
            return Err(ManifestError::Duplicate(m.id.clone()));
        }
        seen.push(&m.id);
    }
    Ok(())
}

/// Adds the `loam:manifest` custom section to a WebAssembly file. This is
/// how a package gets its manifests: a custom section at the end of the
/// file is valid for a module and for a component.
#[must_use]
pub fn wasm_with_manifests(wasm: &[u8], manifests: &str) -> Vec<u8> {
    let mut payload = Vec::new();
    leb128(&mut payload, MANIFEST_SECTION.len());
    payload.extend_from_slice(MANIFEST_SECTION.as_bytes());
    payload.extend_from_slice(manifests.as_bytes());
    let mut out = wasm.to_vec();
    out.push(0); // custom section
    leb128(&mut out, payload.len());
    out.extend_from_slice(&payload);
    out
}

fn leb128(out: &mut Vec<u8>, mut n: usize) {
    loop {
        let byte = u8::try_from(n & 0x7f).unwrap_or(0);
        n >>= 7;
        if n == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}
