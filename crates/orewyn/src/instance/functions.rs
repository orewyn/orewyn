//! Reads the functions and function tags of the data packs in the default world's folder,
//! once, at the start.
//!
//! `ponytail:` a change needs a restart. Upgrade path: `reload` (#1362).

use orewyn_datapack::Packs;

use crate::model::function::{Functions, TagFile, parse_function};
use crate::model::plain_id_part;
use crate::plugin::{Part, Parts};

/// The longest function or tag file that is read.
const MAX_FILE: u64 = 1 << 20;

/// What a file of a pack is.
enum Kind {
    Function,
    Tag,
}

/// `data/<namespace>/function/<path>.mcfunction` or
/// `data/<namespace>/tags/function/<path>.json` as its ID.
fn named(file: &str) -> Option<(Kind, String)> {
    let (namespace, rest) = file.strip_prefix("data/")?.split_once('/')?;
    let (kind, path) = if let Some(rest) = rest.strip_prefix("function/") {
        (Kind::Function, rest.strip_suffix(".mcfunction")?)
    } else {
        let rest = rest.strip_prefix("tags/function/")?;
        (Kind::Tag, rest.strip_suffix(".json")?)
    };
    let plain = plain_id_part(namespace) && path.split('/').all(plain_id_part);
    plain.then(|| (kind, format!("{namespace}:{path}")))
}

/// Takes one function or tag file into what the files before it gave.
fn take(into: &mut Functions, kind: &Kind, id: &str, text: &str) -> Result<(), String> {
    match kind {
        Kind::Function => {
            let function = parse_function(text).map_err(|e| e.to_string())?;
            into.functions.insert(id.to_owned(), function);
        }
        Kind::Tag => {
            let tag = TagFile::parse(text).ok_or("not a tag")?;
            let entries = into.tags.entry(id.to_owned()).or_default();
            if tag.replace {
                entries.clear();
            }
            entries.extend(tag.values);
        }
    }
    Ok(())
}

/// The functions of `packs`. A broken file is named in the log and left out, and the
/// function that it replaces does not come back.
pub(super) fn read(packs: &Packs) -> Functions {
    let mut out = Functions::default();
    packs.each(
        |f| named(f).is_some(),
        MAX_FILE,
        |file, found| {
            let Some((kind, id)) = named(file) else {
                return;
            };
            let read = found.map_err(|e| e.to_string()).and_then(|bytes| {
                let text = String::from_utf8(bytes).map_err(|e| e.to_string())?;
                take(&mut out, &kind, &id, &text)
            });
            if let Err(why) = read {
                if matches!(kind, Kind::Function) {
                    out.functions.remove(&id);
                }
                tracing::warn!(
                    file.path = %file,
                    exception.message = %why,
                    "a data pack file is left out"
                );
            }
        },
    );
    out
}

/// The functions of the data packs; none with `vanilla:commands` off.
pub(crate) fn of(packs: &Packs, parts: Parts) -> Functions {
    if parts.on(Part::Commands) {
        read(packs)
    } else {
        Functions::default()
    }
}
