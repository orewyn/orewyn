//! The `orewyn.toml` of a plugin crate: one `[[plugin]]` table for each plugin.
//!
//! A package carries one TOML document for each plugin
//! ([ADR-0024](../../docs/adr/ADR-0024-manifest-in-a-custom-section.md)). A crate
//! writes them as the tables of one file
//! ([ADR-0069](../../docs/adr/ADR-0069-the-manifest-file-and-how-it-is-embedded.md)).

use crate::plugin::error::ManifestError;
use crate::plugin::manifest::Manifest;
use crate::plugin::section::SEPARATOR;
use crate::toml_error::told_de;

/// Splits the text of an `orewyn.toml` into the manifest documents of a
/// package, joined by the separator line. Each document is checked with
/// [`Manifest::parse`].
///
/// # Errors
///
/// Fails when the text is not TOML, holds anything but `[[plugin]]` tables,
/// or a plugin's manifest is not valid.
pub fn documents_from_orewyn_toml(text: &str) -> Result<String, ManifestError> {
    let doc: toml::Table =
        toml::from_str(text).map_err(|e| ManifestError::Toml(told_de(&e, text)))?;
    let mut docs = Vec::new();
    for (key, value) in &doc {
        if key != "plugin" {
            return Err(ManifestError::Toml(format!(
                "unknown top-level key `{key}`: orewyn.toml holds [[plugin]] tables only"
            )));
        }
        let tables = value.as_array().ok_or_else(|| {
            ManifestError::Toml("`plugin` must be an array of tables, [[plugin]]".into())
        })?;
        for table in tables {
            let one = toml::to_string(table).map_err(|e| ManifestError::Toml(e.to_string()))?;
            Manifest::parse(&one)?;
            docs.push(one);
        }
    }
    if docs.is_empty() {
        return Err(ManifestError::Toml(
            "orewyn.toml has no [[plugin]] table".into(),
        ));
    }
    Ok(docs.join(&format!("\n{SEPARATOR}\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: &str = "[[plugin]]\nid = \"a:one\"\nversion = \"1.0.0\"\n\n[[plugin]]\nid = \"a:two\"\nversion = \"1.0.0\"\n";

    #[test]
    fn two_plugins_make_two_documents() {
        let text = documents_from_orewyn_toml(TWO).unwrap_or_default();
        assert_eq!(text.matches("\n---\n").count(), 1);
        assert!(text.contains("a:one") && text.contains("a:two"));
    }

    #[test]
    fn a_stray_top_level_key_is_refused() {
        assert!(documents_from_orewyn_toml("id = \"a:one\"\n").is_err());
    }
}
