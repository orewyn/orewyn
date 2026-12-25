//! Function tags: each names functions and other tags, over all packs.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

/// How deep tags may name tags.
const MAX_NESTING: usize = 64;

/// One entry of a tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagEntry {
    /// A function, or with a `#` before it a tag.
    pub id: String,
    /// Whether the tag is dropped when nothing has this ID.
    pub required: bool,
}

/// The tag file of one pack.
#[derive(Debug, Default)]
pub struct TagFile {
    /// Whether the entries of the packs before are dropped.
    pub replace: bool,
    /// What this file names.
    pub values: Vec<TagEntry>,
}

/// `namespace:path`, with `minecraft` where none is written.
fn full(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}

impl TagFile {
    /// Reads `{"replace": false, "values": [...]}`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let json: Value = serde_json::from_str(text).ok()?;
        let entry = |v: &Value| {
            let id = v.as_str().or_else(|| v["id"].as_str())?;
            let id = match id.strip_prefix('#') {
                Some(tag) => format!("#{}", full(tag)),
                None => full(id),
            };
            let required = v["required"].as_bool().unwrap_or(true);
            Some(TagEntry { id, required })
        };
        let values = json["values"].as_array()?;
        Some(Self {
            replace: json["replace"].as_bool().unwrap_or(false),
            values: values.iter().map(entry).collect::<Option<_>>()?,
        })
    }
}

/// The functions of each tag, in order and each once. A tag with a required entry that
/// nothing has is left out, and `missing` hears of it.
pub fn resolve_tags<'a>(
    tags: &'a BTreeMap<String, Vec<TagEntry>>,
    has: &dyn Fn(&str) -> bool,
    mut missing: impl FnMut(&str, &str),
) -> BTreeMap<&'a str, Vec<&'a str>> {
    let mut out = BTreeMap::new();
    for (name, entries) in tags {
        let mut found = Found::default();
        match found.add(tags, has, entries, 0) {
            Ok(()) => {
                out.insert(name.as_str(), found.list);
            }
            Err(entry) => missing(name, entry),
        }
    }
    out
}

#[derive(Default)]
struct Found<'a> {
    list: Vec<&'a str>,
    seen: BTreeSet<&'a str>,
}

impl<'a> Found<'a> {
    fn add(
        &mut self,
        tags: &'a BTreeMap<String, Vec<TagEntry>>,
        has: &dyn Fn(&str) -> bool,
        entries: &'a [TagEntry],
        depth: usize,
    ) -> Result<(), &'a str> {
        for entry in entries {
            let id = entry.id.as_str();
            let done = match id.strip_prefix('#') {
                Some(tag) => match tags.get(tag).filter(|_| depth < MAX_NESTING) {
                    // Each tag once, so tags that name each other end.
                    Some(inner) if self.seen.insert(id) => self.add(tags, has, inner, depth + 1),
                    Some(_) => Ok(()),
                    None => Err(id),
                },
                None if has(id) => {
                    if self.seen.insert(id) {
                        self.list.push(id);
                    }
                    Ok(())
                }
                None => Err(id),
            };
            if entry.required {
                done?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_holds_each_function_once_and_needs_the_required_ones() {
        let file = |text: &str| TagFile::parse(text).map(|f| f.values).unwrap_or_default();
        let tags = BTreeMap::from([
            (
                "t:a".to_owned(),
                file(r##"{"values":["t:x",{"id":"t:no","required":false},"#t:b"]}"##),
            ),
            (
                "t:b".to_owned(),
                file(r##"{"values":["t:y","t:x","#t:a"]}"##),
            ),
            ("t:c".to_owned(), file(r#"{"values":["t:x","t:no"]}"#)),
        ]);
        let mut dropped = Vec::new();
        let has = |id: &str| id != "t:no";
        let got = resolve_tags(&tags, &has, |tag, _| dropped.push(tag.to_owned()));
        assert_eq!(got.get("t:a"), Some(&vec!["t:x", "t:y"]));
        assert_eq!(dropped, ["t:c"]);
    }
}
