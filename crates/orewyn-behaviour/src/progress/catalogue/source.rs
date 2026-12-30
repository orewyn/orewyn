//! Vanilla's files, from which catalogues with the advancements of plugins are built.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Catalogue, parse};
use crate::vanilla::progress::predicate::Compiler;
use crate::vanilla::progress::tags::read_dir;
use crate::vanilla::progress::{Error, Id, Tags};

/// Deepest tree accepted, so that walks over it cannot exhaust the stack.
pub(super) const MAX_DEPTH: usize = 256;

/// The advancement files of an extraction, before tags and data packs: what the prepared
/// data file keeps of them.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Files(BTreeMap<Id, File>);

impl Files {
    /// Reads the advancements of an extraction (`data/vanilla/<version>`).
    ///
    /// # Errors
    ///
    /// Fails when there is no `advancement` directory or a file cannot be read.
    pub fn read(vanilla_dir: &Path) -> Result<Self, Error> {
        crate::extraction::check(vanilla_dir)?;
        let dir = vanilla_dir.join("data/minecraft/advancement");
        if !dir.is_dir() {
            return Err(Error::invalid(
                dir.display().to_string(),
                "missing: run `cargo xtask extract-data`",
            ));
        }
        let mut files = BTreeMap::new();
        read_dir(&dir, "", &mut |name, value| {
            files.insert(Id::parse(name)?, File::of(&value));
            Ok(())
        })?;
        Ok(Self(files))
    }
}

/// The advancement files and tags of an extraction, with what data packs change.
#[derive(Debug)]
pub struct Source {
    files: BTreeMap<Id, File>,
    tags: Tags,
    /// How many of vanilla's [`without_vanilla`](Self::without_vanilla) took away.
    dropped: usize,
    /// The names that data packs give or take away.
    packs: BTreeSet<Id>,
}

/// One advancement file, kept as text: a tree of JSON values takes several
/// times the memory, and it is read again only to build a catalogue.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct File {
    parent: Option<String>,
    json: Box<str>,
}

impl File {
    fn of(value: &Value) -> Self {
        Self {
            parent: parent_of(value).map(str::to_owned),
            json: value.to_string().into_boxed_str(),
        }
    }
}

/// An advancement that is waiting to be placed.
#[derive(Clone, Copy)]
enum Body<'a> {
    Text(&'a str),
    Tree(&'a Value),
}

impl Body<'_> {
    fn tree(self, id: &Id) -> Result<Value, Error> {
        match self {
            Self::Tree(value) => Ok(value.clone()),
            Self::Text(json) => serde_json::from_str(json).map_err(|source| Error::Json {
                context: id.to_string(),
                source,
            }),
        }
    }
}

fn parent_of(value: &Value) -> Option<&str> {
    value.get("parent").and_then(Value::as_str)
}

impl Source {
    /// Takes vanilla's `files`, and the tags of `tags`.
    ///
    /// # Errors
    ///
    /// Fails when a tag or a member is no identifier.
    pub fn new(files: Files, tags: &orewyn_datapack::Tags) -> Result<Self, Error> {
        Ok(Self {
            files: files.0,
            tags: Tags::of(tags)?,
            dropped: 0,
            packs: BTreeSet::new(),
        })
    }

    /// Drops vanilla's advancements and keeps its tags, which plugins' ones name.
    #[must_use]
    pub fn without_vanilla(mut self) -> Self {
        self.dropped += self.files.len();
        self.files.clear();
        self
    }

    /// Takes what data packs change: each advancement replaces vanilla's of its name, and
    /// `None` takes it away.
    #[must_use]
    pub fn replaced<'a>(
        mut self,
        given: impl IntoIterator<Item = (Id, Option<&'a Value>)>,
    ) -> Self {
        for (id, value) in given {
            self.packs.insert(id.clone());
            match value {
                Some(value) => self.files.insert(id, File::of(value)),
                None => self.files.remove(&id),
            };
        }
        self
    }

    /// How many advancements of vanilla's were dropped: none while they are there.
    #[must_use]
    pub fn dropped(&self) -> usize {
        self.dropped
    }

    /// Whether a data pack gives the advancement `id` or takes it away.
    #[must_use]
    pub fn packs_say(&self, id: &Id) -> bool {
        self.packs.contains(id)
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

    /// The catalogue of the files and `added`, which wins over a file of its name. One whose
    /// parent is in neither is left out, as vanilla does, and so is what hangs below it.
    ///
    /// # Errors
    ///
    /// Fails when a file is not an advancement.
    pub fn catalogue<'a>(
        &'a self,
        added: impl IntoIterator<Item = (&'a Id, &'a Value)>,
    ) -> Result<Catalogue, Error> {
        // The files are placed like the added ones, so that the depth limit counts them.
        let mut depths: BTreeMap<&Id, usize> = BTreeMap::new();
        let added: BTreeMap<&Id, &Value> = added.into_iter().collect();
        let files = self.files.iter().filter(|(id, _)| !added.contains_key(id));
        let files = files.map(|(id, f)| (id, f.parent.as_deref(), Body::Text(&f.json)));
        let added = added.iter();
        let added = added.map(|(&id, &v)| (id, parent_of(v), Body::Tree(v)));
        let mut waiting: Vec<_> = files.chain(added).collect();
        let mut kept = Vec::new();
        loop {
            let before = waiting.len();
            waiting.retain(|&(id, parent, body)| {
                let depth = match parent.map(Id::parse) {
                    None => Some(0),
                    Some(Ok(parent)) => depths.get(&parent).map(|d| d + 1),
                    Some(Err(_)) => None,
                };
                let Some(depth) = depth.filter(|d| *d < MAX_DEPTH) else {
                    return true;
                };
                depths.insert(id, depth);
                kept.push((id, body));
                false
            });
            if waiting.len() == before {
                break;
            }
        }
        for (id, ..) in waiting {
            tracing::warn!(
                minecraft.advancement.id = %id,
                "advancement left out: its parent is not there"
            );
        }
        let mut files = Vec::with_capacity(kept.len());
        for (id, body) in kept {
            files.push((id.clone(), body.tree(id)?));
        }
        Catalogue::from_json(files, &self.tags)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use serde_json::json;

    use super::Source;
    use crate::vanilla::progress::{Id, Tags};

    #[test]
    fn what_hangs_from_nothing_is_left_out() {
        let source = Source {
            files: BTreeMap::new(),
            tags: Tags::default(),
            dropped: 0,
            packs: BTreeSet::new(),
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
