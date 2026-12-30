//! Vanilla's advancement files, read and kept as text.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::vanilla::progress::tags::read_dir;
use crate::vanilla::progress::{Error, Id};

/// The advancement files of an extraction, before tags and data packs: what the prepared
/// data file keeps of them.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Files(pub(super) BTreeMap<Id, File>);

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

/// One advancement file, kept as text: a tree of JSON values takes several
/// times the memory, and it is read again only to build a catalogue.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct File {
    pub(super) parent: Option<String>,
    pub(super) json: Box<str>,
}

impl File {
    pub(super) fn of(value: &Value) -> Self {
        Self {
            parent: parent_of(value).map(str::to_owned),
            json: value.to_string().into_boxed_str(),
        }
    }
}

pub(super) fn parent_of(value: &Value) -> Option<&str> {
    value.get("parent").and_then(Value::as_str)
}
