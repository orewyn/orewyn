//! What `pack.mcmeta` says about a pack: its overlays, its filter and its feature flags.

use regex::{Regex, RegexBuilder};
use serde_json::Value;

/// The most overlays and the most patterns of one filter.
const MAX_OVERLAYS: usize = 64;
const MAX_PATTERNS: usize = 64;
/// The longest pattern of a filter, and the most memory that one may compile to.
const MAX_PATTERN: usize = 256;
const MAX_COMPILED: usize = 64 * 1024;

/// One side of a filter's patterns. A pattern that is left out matches everything.
type Patterns = Vec<Option<Regex>>;

/// Vanilla's `filter`: it hides a file whose namespace matches a namespace pattern and whose
/// path matches a path pattern, of any of its entries.
#[derive(Debug, Default)]
pub(crate) struct Filter {
    namespaces: Patterns,
    paths: Patterns,
}

#[derive(Debug, Default)]
pub(crate) struct Meta {
    /// The folders of the overlays for this game, in the order of the file.
    pub(crate) overlays: Vec<String>,
    pub(crate) filter: Filter,
    /// Why the filter of the file is not applied.
    pub(crate) ignored: Option<String>,
}

impl Filter {
    /// Whether it hides nothing at all.
    pub(crate) fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    pub(crate) fn hides(&self, namespace: &str, path: &str) -> bool {
        let any = |of: &Patterns, text: &str| {
            of.iter()
                .any(|p| p.as_ref().is_none_or(|p| p.is_match(text)))
        };
        any(&self.namespaces, namespace) && any(&self.paths, path)
    }
}

fn pattern(of: &Value) -> Result<Option<Regex>, String> {
    let Some(text) = of.as_str() else {
        return match of {
            Value::Null => Ok(None),
            _ => Err("a filter pattern is not a string".into()),
        };
    };
    if text.len() > MAX_PATTERN {
        return Err("a filter pattern is too long".into());
    }
    let built = RegexBuilder::new(text).size_limit(MAX_COMPILED).build();
    built.map(Some).map_err(|e| e.to_string())
}

fn filter(of: &Value) -> Result<Filter, String> {
    let mut filter = Filter::default();
    if of.is_null() {
        return Ok(filter);
    }
    let entries = of["block"].as_array().ok_or("filter has no block list")?;
    if entries.len() > MAX_PATTERNS {
        return Err("the filter has too many entries".into());
    }
    for entry in entries {
        if !entry.is_object() {
            return Err("a filter entry is not an object".into());
        }
        filter.namespaces.push(pattern(&entry["namespace"])?);
        filter.paths.push(pattern(&entry["path"])?);
    }
    Ok(filter)
}

/// A format as `129` or `[129, 0]`; `minor` where it names none.
fn format(of: &Value, minor: u32) -> Option<(u32, u32)> {
    let number = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok());
    match of.as_array().map(Vec::as_slice) {
        None => number(of).map(|major| (major, minor)),
        Some([major]) => Some((number(major)?, minor)),
        Some([major, minor]) => Some((number(major)?, number(minor)?)),
        Some(_) => None,
    }
}

/// The formats that an overlay is for: `min_format` and `max_format`, or the older
/// `formats` of major versions.
fn range(entry: &Value) -> Option<((u32, u32), (u32, u32))> {
    let (min, max) = if entry["min_format"].is_null() && entry["max_format"].is_null() {
        match &entry["formats"] {
            Value::Array(both) => match both.as_slice() {
                [min, max] => (min, max),
                _ => return None,
            },
            Value::Object(both) => (both.get("min_inclusive")?, both.get("max_inclusive")?),
            one => (one, one),
        }
    } else {
        (&entry["min_format"], &entry["max_format"])
    };
    Some((format(min, 0)?, format(max, u32::MAX)?))
}

fn overlays(of: &Value, game: (u32, u32)) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    if of.is_null() {
        return Ok(out);
    }
    let entries = of["entries"].as_array().ok_or("overlays has no entries")?;
    if entries.len() > MAX_OVERLAYS {
        return Err("there are too many overlays".into());
    }
    for entry in entries {
        let folder = entry["directory"].as_str().unwrap_or_default();
        let plain = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
        if matches!(folder, "" | "." | "..") || !folder.chars().all(plain) {
            return Err("an overlay has no usable directory".into());
        }
        let (min, max) = range(entry).ok_or("an overlay has no formats")?;
        if min <= game && game <= max {
            // The last place of a folder counts, and it is walked once.
            out.retain(|o| o != folder);
            out.push(folder.to_owned());
        }
    }
    Ok(out)
}

impl Meta {
    /// Reads `pack.mcmeta` for a game of the data pack format `game`, or says why the pack
    /// is left out.
    pub(crate) fn parse(bytes: &[u8], game: (u32, u32)) -> Result<Self, String> {
        let json: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if json["pack"]["description"].is_null() {
            return Err("pack.mcmeta has no pack description".into());
        }
        // The game runs no experiment, so a pack that needs a flag cannot work.
        let flags = json["features"]["enabled"].as_array();
        let needs = flags
            .into_iter()
            .flatten()
            .find(|f| !matches!(f.as_str(), Some("minecraft:vanilla" | "vanilla")));
        if let Some(flag) = needs {
            return Err(format!("it needs the feature flag {flag}"));
        }
        let overlays = overlays(&json["overlays"], game)?;
        // As in vanilla, a filter that cannot be read filters nothing.
        let (filter, ignored) = match filter(&json["filter"]) {
            Ok(filter) => (filter, None),
            Err(why) => (Filter::default(), Some(why)),
        };
        Ok(Self {
            overlays,
            filter,
            ignored,
        })
    }
}
