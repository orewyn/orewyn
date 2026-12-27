//! The named predicates and item modifiers, parsed where a table names them and copied into it.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use orewyn_datapack::Changes;
use serde_json::Value;

use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::Id;

/// The most names that are open inside each other.
const MAX_DEPTH: usize = 32;
/// The most bytes of files of packs that one load copies into tables, so that files that
/// name each other twice cannot fill the memory (CWE-400).
const MAX_COPIED: usize = 8 << 20;

/// What a name stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum What {
    Predicate,
    Modifier,
}

impl What {
    fn folder(self) -> &'static str {
        match self {
            Self::Predicate => "predicate",
            Self::Modifier => "item_modifier",
        }
    }
}

#[derive(Debug)]
struct File {
    /// `None` if there is nothing under the name: it does nothing and is never true.
    json: Option<Value>,
    /// Whether a pack gave it. One of these that cannot be read is left out.
    pack: bool,
    /// The length of the JSON of a pack's file.
    len: usize,
}

/// Every named file of vanilla and the packs.
#[derive(Debug, Default)]
pub(crate) struct Library(BTreeMap<(What, Id), File>);

impl Library {
    pub(crate) fn vanilla(&mut self, what: What, files: Vec<(Id, Value)>) {
        for (name, json) in files {
            let file = File {
                json: Some(json),
                pack: false,
                len: 0,
            };
            self.0.insert((what, name), file);
        }
    }

    pub(crate) fn packs(&mut self, what: What, changes: &Changes) {
        for (name, json) in changes {
            let file = File {
                len: json.as_ref().map_or(0, |j| j.to_string().len()),
                json: json.clone(),
                pack: true,
            };
            self.0.insert((what, Id::from(name.as_str())), file);
        }
    }

    /// The names of the files that packs gave.
    pub(crate) fn of_packs(&self) -> impl Iterator<Item = (What, &Id)> {
        let packs = self.0.iter().filter(|(_, f)| f.pack);
        packs.map(|((what, name), _)| (*what, name))
    }

    /// Leaves out the files of packs that could not be read.
    pub(crate) fn leave_out(&mut self, broken: &BTreeSet<(What, Id)>) {
        for key in broken {
            if let Some(file) = self.0.get_mut(key) {
                file.json = None;
            }
        }
    }
}

/// Names the file of a pack that is left out in the log.
pub(crate) fn left_out(folder: &str, name: &str, why: &LootError) {
    let (namespace, path) = name.split_once(':').unwrap_or(("minecraft", name));
    tracing::warn!(
        file.path = %format_args!("data/{namespace}/{folder}/{path}.json"),
        exception.message = %why,
        "a file of a data pack is left out"
    );
}

/// The names that are being parsed.
#[derive(Debug)]
pub(crate) struct Opening {
    open: RefCell<Vec<(What, Id)>>,
    broken: RefCell<BTreeSet<(What, Id)>>,
    copied: Cell<usize>,
}

impl Default for Opening {
    fn default() -> Self {
        Self {
            open: RefCell::default(),
            broken: RefCell::default(),
            copied: Cell::new(MAX_COPIED),
        }
    }
}

impl Opening {
    /// What `parse` makes of the file of `name`; `None` if the name stands for nothing.
    pub(crate) fn file<T>(
        &self,
        library: &Library,
        what: What,
        name: &Id,
        at: &str,
        parse: impl FnOnce(&Value) -> Result<T, LootError>,
    ) -> Result<Option<T>, LootError> {
        let key = (what, Id::clone(name));
        let invalid = |why: String| LootError::invalid(at, why);
        let file = library
            .0
            .get(&key)
            .ok_or_else(|| invalid(format!("unknown {} `{name}`", what.folder())))?;
        let Some(json) = &file.json else {
            return Ok(None);
        };
        if self.broken.borrow().contains(&key) {
            return Ok(None);
        }
        if self.open.borrow().contains(&key) {
            return Err(invalid(format!("`{name}` contains itself")));
        }
        if self.open.borrow().len() >= MAX_DEPTH {
            return Err(invalid(format!("`{name}` is nested too deep")));
        }
        if file.pack {
            let Some(left) = self.copied.get().checked_sub(file.len) else {
                left_out(what.folder(), name, &invalid("too much is copied".into()));
                self.broken.borrow_mut().insert(key);
                return Ok(None);
            };
            self.copied.set(left);
        }
        self.open.borrow_mut().push(key.clone());
        let parsed = parse(json);
        self.open.borrow_mut().pop();
        match parsed {
            Err(why) if file.pack => {
                left_out(what.folder(), name, &why);
                self.broken.borrow_mut().insert(key);
                Ok(None)
            }
            parsed => parsed.map(Some),
        }
    }

    pub(crate) fn broken(self) -> BTreeSet<(What, Id)> {
        self.broken.into_inner()
    }
}
