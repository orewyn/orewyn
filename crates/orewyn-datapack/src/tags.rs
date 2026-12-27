//! The tags of every registry, with nested tags resolved. A later file adds to a tag unless
//! it says `replace`.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

/// The deepest nesting of tags that is followed.
const MAX_DEPTH: usize = 64;

/// A registry, such as `block` or `worldgen/biome`, and a tag, such as `minecraft:logs`.
type Key = (String, String);

#[derive(Debug, Clone)]
struct Entry {
    /// An ID, or a tag after `#`.
    value: String,
    required: bool,
}

fn full(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}

/// The `values` of a tag file and whether it replaces what is below it.
fn parse(file: &Value) -> Result<(bool, Vec<Entry>), String> {
    let replace = match file.get("replace") {
        None => false,
        Some(v) => v.as_bool().ok_or("`replace` is no boolean")?,
    };
    let values = file.get("values").and_then(Value::as_array);
    let entries = values.ok_or("a tag has no `values`")?.iter().map(|v| {
        let (id, required) = if let Value::String(id) = v {
            (id.as_str(), true)
        } else {
            let id = v.get("id").and_then(Value::as_str);
            let required = v.get("required").map_or(Some(true), Value::as_bool);
            (
                id.ok_or("a tag entry has no ID")?,
                required.ok_or("`required` is no boolean")?,
            )
        };
        let value = match id.strip_prefix('#') {
            Some(tag) => format!("#{}", full(tag)),
            None => full(id),
        };
        Ok::<_, String>(Entry { value, required })
    });
    Ok((replace, entries.collect::<Result<_, _>>()?))
}

/// The tag files as they are read, before the nested tags are resolved.
#[derive(Default)]
pub(crate) struct Builder(BTreeMap<Key, Vec<Entry>>);

impl Builder {
    /// Adds a file of the vanilla data, which is taken as it is.
    pub(crate) fn vanilla(
        &mut self,
        registry: String,
        id: String,
        file: &Value,
    ) -> Result<(), String> {
        let (_, entries) = parse(file)?;
        self.0.insert((registry, id), entries);
        Ok(())
    }

    /// Adds a file of a pack. It is left out as a whole if it names an entry that there is
    /// not and that is `required`.
    pub(crate) fn pack(
        &mut self,
        registry: String,
        id: String,
        file: &Value,
        known: &dyn Fn(&str, &str) -> bool,
    ) -> Result<(), String> {
        let (replace, mut entries) = parse(file)?;
        let there = |e: &Entry| e.value.starts_with('#') || known(&registry, &e.value);
        let missing = entries.iter().find(|e| e.required && !there(e));
        let missing = missing.map(|e| format!("there is no {registry} `{}`", e.value));
        entries.retain(there);
        let tag = self.0.entry((registry, id)).or_default();
        if replace {
            tag.clear();
        }
        if let Some(why) = missing {
            return Err(why);
        }
        tag.extend(entries);
        Ok(())
    }

    pub(crate) fn finish(self, digest: u64) -> Tags {
        let mut tags: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
        for key in self.0.keys() {
            let mut out = Vec::new();
            self.resolve(key, &mut vec![], &mut BTreeSet::new(), &mut out);
            let registry = tags.entry(key.0.clone()).or_default();
            registry.insert(key.1.clone(), out);
        }
        Tags { tags, digest }
    }

    /// Adds the members of `key` to `out`, nested tags in place and each once.
    fn resolve(
        &self,
        key: &Key,
        path: &mut Vec<String>,
        seen: &mut BTreeSet<String>,
        out: &mut Vec<String>,
    ) {
        path.push(key.1.clone());
        for entry in self.0.get(key).into_iter().flatten() {
            let Some(nested) = entry.value.strip_prefix('#') else {
                if seen.insert(entry.value.clone()) {
                    out.push(entry.value.clone());
                }
                continue;
            };
            let nested = (key.0.clone(), nested.to_owned());
            let cycle = path.contains(&nested.1) || path.len() >= MAX_DEPTH;
            if !cycle && self.0.contains_key(&nested) {
                self.resolve(&nested, path, seen, out);
            } else if entry.required {
                tracing::warn!(
                    minecraft.tag.id = %path.first().map_or("", String::as_str),
                    exception.message = %if cycle {
                        format!("`#{}` includes itself", nested.1)
                    } else {
                        format!("there is no tag `#{}`", nested.1)
                    },
                    "a tag leaves out a nested tag"
                );
            }
        }
        path.pop();
    }
}

/// The tags of every registry. A registry is named by its folder, such as `block` or
/// `worldgen/biome`, and a tag and its members by their full IDs.
#[derive(Debug, Default)]
pub struct Tags {
    tags: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    digest: u64,
}

impl Tags {
    /// The members of `tag`, with or without `#` and `minecraft:`, in the order of the
    /// files and each once.
    #[must_use]
    pub fn members(&self, registry: &str, tag: &str) -> Option<&[String]> {
        let tag = full(tag.strip_prefix('#').unwrap_or(tag));
        self.tags.get(registry)?.get(&tag).map(Vec::as_slice)
    }

    /// Every tag of a registry with its members.
    pub fn of(&self, registry: &str) -> impl Iterator<Item = (&str, &[String])> {
        let tags = self.tags.get(registry).into_iter().flatten();
        tags.map(|(tag, members)| (tag.as_str(), members.as_slice()))
    }

    /// The registries that have tags.
    pub fn registries(&self) -> impl Iterator<Item = &str> {
        self.tags.keys().map(String::as_str)
    }

    /// A number that differs when packs gave other files; 0 if they gave none.
    #[must_use]
    pub fn from_packs(&self) -> u64 {
        self.digest
    }
}
