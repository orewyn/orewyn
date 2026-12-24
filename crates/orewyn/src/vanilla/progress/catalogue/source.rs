//! Vanilla's files, from which catalogues with the advancements of plugins are built.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

use super::{Catalogue, parse};
use crate::vanilla::progress::predicate::Compiler;
use crate::vanilla::progress::tags::read_dir;
use crate::vanilla::progress::{Error, Id, Tags};

/// Deepest tree accepted, so that walks over it cannot exhaust the stack.
pub(super) const MAX_DEPTH: usize = 256;

/// The advancement files and tags of an extraction.
#[derive(Debug)]
pub struct Source {
    files: BTreeMap<Id, Value>,
    tags: Tags,
}

impl Source {
    /// Reads the advancements and tags of an extraction (`data/vanilla/<version>`).
    ///
    /// # Errors
    ///
    /// Fails when there is no `advancement` directory or a file cannot be read.
    pub fn load(vanilla_dir: &Path) -> Result<Self, Error> {
        crate::extraction::check(vanilla_dir)?;
        let data = vanilla_dir.join("data/minecraft");
        let dir = data.join("advancement");
        if !dir.is_dir() {
            return Err(Error::invalid(
                dir.display().to_string(),
                "missing: run `cargo xtask extract-data`",
            ));
        }
        let tags = Tags::load(&data.join("tags"))?;
        let mut files = BTreeMap::new();
        read_dir(&dir, "", &mut |name, value| {
            files.insert(Id::parse(name)?, value);
            Ok(())
        })?;
        Ok(Self { files, tags })
    }

    /// Whether `value` is an advancement whose every condition can be checked.
    ///
    /// # Errors
    ///
    /// It is not an advancement, or a part of it would never be true.
    pub fn check(&self, id: &Id, value: &Value) -> Result<(), Error> {
        let mut unsupported = BTreeSet::new();
        let mut compiler = Compiler {
            tags: &self.tags,
            context: id.as_str(),
            unsupported: &mut unsupported,
        };
        parse::advancement(&mut compiler, value)?;
        if unsupported.is_empty() {
            return Ok(());
        }
        let parts: Vec<_> = unsupported.into_iter().collect();
        let why = format!("cannot check {}", parts.join(", "));
        Err(Error::invalid(id.as_str(), why))
    }

    /// The catalogue of vanilla's advancements and `added`. An added one whose parent
    /// is in neither is left out, as vanilla does, and so is what hangs below it.
    ///
    /// # Errors
    ///
    /// Fails when a file is not an advancement.
    pub fn catalogue<'a>(
        &'a self,
        added: impl IntoIterator<Item = (&'a Id, &'a Value)>,
    ) -> Result<Catalogue, Error> {
        // Vanilla's are placed like the added ones, so that the depth limit counts them.
        let mut depths: BTreeMap<&Id, usize> = BTreeMap::new();
        let mut waiting: Vec<_> = self.files.iter().chain(added).collect();
        let mut kept = Vec::new();
        loop {
            let before = waiting.len();
            waiting.retain(|&(id, value)| {
                let parent = value.get("parent").and_then(Value::as_str);
                let depth = match parent.map(Id::parse) {
                    None => Some(0),
                    Some(Ok(parent)) => depths.get(&parent).map(|d| d + 1),
                    Some(Err(_)) => None,
                };
                let Some(depth) = depth.filter(|d| *d < MAX_DEPTH) else {
                    return true;
                };
                depths.insert(id, depth);
                kept.push((id, value));
                false
            });
            if waiting.len() == before {
                break;
            }
        }
        for (id, _) in waiting {
            tracing::warn!(%id, "advancement left out: its parent is not there");
        }
        let files = kept.into_iter().map(|(id, v)| (id.clone(), v.clone()));
        Catalogue::from_json(files, &self.tags)
    }

    /// Whether vanilla has an advancement of this identifier.
    #[must_use]
    pub fn has(&self, id: &Id) -> bool {
        self.files.contains_key(id)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::Source;
    use crate::vanilla::progress::{Id, Tags};

    #[test]
    fn what_hangs_from_nothing_is_left_out() {
        let source = Source {
            files: BTreeMap::new(),
            tags: Tags::default(),
        };
        let at = |parent: Option<&str>| {
            let mut v = json!({"criteria": {"a": {"trigger": "minecraft:impossible"}}});
            if let Some(parent) = parent {
                v["parent"] = parent.into();
            }
            v
        };
        let added: BTreeMap<Id, _> = [
            // A child that sorts before its parent.
            ("t:a", at(Some("t:b"))),
            ("t:b", at(None)),
            ("t:orphan", at(Some("t:nowhere"))),
            ("t:loop", at(Some("t:pool"))),
            ("t:pool", at(Some("t:loop"))),
        ]
        .into_iter()
        .filter_map(|(id, v)| Some((Id::parse(id).ok()?, v)))
        .collect();
        let built = source.catalogue(&added).map(|c| c.len());
        assert_eq!(built.ok(), Some(2));
    }
}
