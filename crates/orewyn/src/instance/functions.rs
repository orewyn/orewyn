//! Reads the functions and function tags of the data packs in the default world's folder,
//! once, at the start.
//!
//! `ponytail:` a change needs a restart, and every pack counts, whatever the world's enabled
//! list says. Upgrade path: `reload` (#1362) and data packs as a whole.

use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::instance::game_tests::pack::Pack;
use crate::model::function::{Functions, TagFile, parse_function};
use crate::model::plain_id_part;
use crate::plugin::{Part, Parts};

/// The longest function or tag file that is read.
const MAX_FILE: u64 = 1 << 20;
/// The most files of one pack that are looked at.
const MAX_FILES: usize = 100_000;
/// The most bytes of functions and tags that are read in all.
const MAX_TOTAL: u64 = 64 << 20;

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

/// Takes the files of one pack into what the packs before it gave. A broken file is named in
/// the log and left out.
fn add(into: &mut Functions, pack: &Pack, left: &mut u64) {
    let mut files = pack.files(MAX_FILES);
    files.retain(|f| named(f).is_some());
    files.sort();
    pack.read_each(&files, MAX_FILE.min(*left), |file, found| {
        // A file that fails to read may have been inflated up to its limit, so it counts.
        if found.is_err() {
            *left = left.saturating_sub(MAX_FILE.min(*left));
        }
        let read = found.map_err(|e| e.to_string()).and_then(|bytes| {
            *left = left.saturating_sub(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
            let text = String::from_utf8(bytes).map_err(|e| e.to_string())?;
            let Some((kind, id)) = named(file) else {
                return Ok(());
            };
            take(into, &kind, &id, &text)
        });
        if let Err(why) = read {
            tracing::warn!(
                file.path = %file,
                exception.message = %why,
                "a data pack file is left out"
            );
        }
        MAX_FILE.min(*left)
    });
}

/// The functions of the packs of a world folder.
pub(super) fn read(world: &Path) -> Functions {
    let mut out = Functions::default();
    let mut left = MAX_TOTAL;
    for pack in Pack::of_world(world) {
        add(&mut out, &pack, &mut left);
    }
    out
}

/// The functions of the default world, if a folder keeps it; none with
/// `vanilla:commands` off.
pub(crate) fn of(config: &Config, parts: Parts) -> Functions {
    crate::instance::player_store::saved_world(config)
        .filter(|_| parts.on(Part::Commands))
        .map(|world| read(&PathBuf::from(&world.path)))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests fail loudly")]

    use super::*;

    /// A file over the limit is inflated that far, so it counts against the total
    /// (CWE-409).
    #[test]
    fn files_over_the_limit_use_up_the_total() {
        let world = tempfile::tempdir().unwrap();
        let folder = world.path().join("datapacks/p/data/t/function");
        std::fs::create_dir_all(&folder).unwrap();
        let long = vec![b'#'; usize::try_from(MAX_FILE).unwrap() + 1];
        for i in 0..MAX_TOTAL / MAX_FILE {
            std::fs::write(folder.join(format!("a{i}.mcfunction")), &long).unwrap();
        }
        std::fs::write(folder.join("z.mcfunction"), "say z").unwrap();
        assert!(read(world.path()).functions.is_empty());
    }
}
