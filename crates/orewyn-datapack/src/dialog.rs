//! A dialog of the packs, ready to be shown with those that it leads to. A client knows
//! only the dialogs of the registry, so an entry of a list is put in its place, and a
//! dialog that a button or a text shows becomes a click that asks for it.

use serde_json::{Value, json};

use crate::Packs;

/// The longest file of one dialog.
const MAX_FILE: u64 = 256 << 10;
/// The most bytes of the files that are read for one showing.
const MAX_BYTES: usize = 1 << 20;
/// The most dialogs that are read for one showing.
const MAX_DIALOGS: usize = 32;
/// The deepest that lists nest.
const MAX_DEPTH: usize = 4;

/// What the reader of a dialog knows beside the packs.
pub struct Showing<'a> {
    /// The ID of the `custom` click that asks for a dialog; its payload is the ID of that
    /// dialog.
    pub link: &'a str,
    /// Whether the client knows a dialog by this ID.
    pub known: &'a dyn Fn(&str) -> bool,
    /// The members of a tag of dialogs, named without `#`.
    pub tag: &'a dyn Fn(&str) -> Option<Vec<String>>,
}

struct Reader<'a> {
    packs: &'a Packs,
    showing: &'a Showing<'a>,
    /// The dialogs that are open around the one that is read.
    open: Vec<String>,
    /// The dialogs that are shown: the one asked for, then those that clicks ask for.
    set: Vec<String>,
    held: usize,
    bytes: usize,
    /// The dialog that is shown first, when it is written out and no file has it.
    written: Option<Value>,
}

/// `name` with its namespace.
fn full(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

fn file(name: &str) -> Option<String> {
    let (space, path) = name.split_once(':')?;
    Some(format!("data/{space}/dialog/{path}.json"))
}

impl Packs {
    /// Whether a pack gives the dialog `name`.
    #[must_use]
    pub fn has_dialog(&self, name: &str) -> bool {
        file(&full(name)).is_some_and(|f| self.copies(&f) > 0)
    }

    /// The dialog `name` of the packs and, after it, every dialog of the packs that a
    /// click in one of them shows, each with its ID; `None` if no pack gives `name`.
    #[must_use]
    pub fn dialog(
        &self,
        name: &str,
        showing: &Showing<'_>,
    ) -> Option<Result<Vec<(String, Value)>, String>> {
        let name = full(name);
        self.has_dialog(&name)
            .then(|| Reader::new(self, showing, name, None).all())
    }

    /// The dialog `written`, which no pack holds, with the dialogs of the packs that it
    /// leads to, as [`Packs::dialog`] gives them. The first has an empty ID.
    ///
    /// # Errors
    ///
    /// As a dialog of a pack: it lacks a `type` or a `title`, names a dialog that is not
    /// there or holds too many.
    pub fn written_dialog(
        &self,
        written: Value,
        showing: &Showing<'_>,
    ) -> Result<Vec<(String, Value)>, String> {
        Reader::new(self, showing, String::new(), Some(written)).all()
    }
}

impl<'a> Reader<'a> {
    fn new(
        packs: &'a Packs,
        showing: &'a Showing<'a>,
        first: String,
        written: Option<Value>,
    ) -> Self {
        Self {
            packs,
            showing,
            open: Vec::new(),
            set: vec![first],
            held: 0,
            bytes: 0,
            written,
        }
    }

    fn all(&mut self) -> Result<Vec<(String, Value)>, String> {
        let mut out = Vec::new();
        while let Some(name) = self.set.get(out.len()).cloned() {
            let dialog = self.read(&name)?;
            out.push((name, dialog));
        }
        Ok(out)
    }

    fn read(&mut self, name: &str) -> Result<Value, String> {
        let why = |e: &dyn std::fmt::Display| format!("the dialog `{name}`: {e}");
        if self.open.iter().any(|o| o == name) {
            return Err(why(&"it leads back to itself"));
        }
        self.held += 1;
        if self.open.len() >= MAX_DEPTH || self.held > MAX_DIALOGS {
            return Err(why(&"it holds too many dialogs"));
        }
        let mut dialog = match self.written.take() {
            Some(written) => written,
            None => self.file(name)?,
        };
        // `ponytail:` the client checks the rest, as it does for a dialog in a sign.
        // Upgrade path: parse the whole form of vanilla's codec here.
        let has = |key: &str| dialog.get(key).is_some();
        if !(has("type") && has("title")) {
            return Err(why(&"it has no `type` and `title`"));
        }
        self.open.push(name.to_owned());
        let walked = self.walk(&mut dialog);
        self.open.pop();
        walked.map(|()| dialog)
    }

    /// The dialog that the packs give for `name`.
    fn file(&mut self, name: &str) -> Result<Value, String> {
        let why = |e: &dyn std::fmt::Display| format!("the dialog `{name}`: {e}");
        let file = file(name).ok_or_else(|| why(&"its name is no ID"))?;
        let top = self.packs.copies(&file).checked_sub(1);
        let bytes = top.and_then(|top| self.packs.read_copy(&file, top, MAX_FILE));
        let bytes = bytes
            .ok_or_else(|| why(&"it is not there"))?
            .map_err(|e| why(&e))?;
        self.bytes = self.bytes.saturating_add(bytes.len());
        if self.bytes > MAX_BYTES {
            return Err(why(&"its dialogs are too large"));
        }
        serde_json::from_slice(&bytes).map_err(|e| why(&e))
    }

    /// Looks for the dialogs that `value` names.
    fn walk(&mut self, value: &mut Value) -> Result<(), String> {
        match value {
            Value::Array(items) => items.iter_mut().try_for_each(|v| self.walk(v)),
            Value::Object(map) => {
                let is = |key: &str, what: &str| {
                    let found = map.get(key).and_then(Value::as_str);
                    found.is_some_and(|f| full(f) == full(what))
                };
                // A button's action, or a click on a text.
                let shows = ["type", "action"]
                    .into_iter()
                    .find(|k| is(k, "show_dialog"));
                let list = is("type", "dialog_list");
                if let Some(kind) = shows
                    && let Some(name) = map.get("dialog").and_then(Value::as_str)
                    && let Some(name) = self.linked(name)?
                {
                    map.remove("dialog");
                    map.insert(kind.to_owned(), json!("minecraft:custom"));
                    map.insert("id".to_owned(), json!(self.showing.link));
                    map.insert("payload".to_owned(), json!(name));
                    return map.values_mut().try_for_each(|v| self.walk(v));
                }
                for (key, child) in map.iter_mut() {
                    if list && key == "dialogs" {
                        self.entries(child)?;
                    } else if !(shows.is_some() && key == "dialog" && child.is_string()) {
                        self.walk(child)?;
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// The ID of the dialog of the packs that a click shows; `None` for one that the
    /// client has.
    fn linked(&mut self, name: &str) -> Result<Option<String>, String> {
        let id = full(name);
        if !name.starts_with('#') && self.packs.has_dialog(&id) {
            if !self.set.contains(&id) {
                self.set.push(id.clone());
            }
            return Ok(Some(id));
        }
        if (self.showing.known)(&id) {
            return Ok(None);
        }
        Err(format!("there is no dialog `{name}`"))
    }

    /// The entries of a list: an ID, a tag, a dialog, or a list of IDs and dialogs.
    fn entries(&mut self, value: &mut Value) -> Result<(), String> {
        match value {
            Value::String(name) => {
                if let Some(tag) = name.strip_prefix('#') {
                    let members = (self.showing.tag)(&full(tag));
                    let members = members.ok_or_else(|| format!("there is no dialog `{name}`"))?;
                    *value = members.into_iter().map(Value::String).collect();
                    return self.entries(value);
                }
                let id = full(name);
                if self.packs.has_dialog(&id) {
                    *value = self.read(&id)?;
                } else if !(self.showing.known)(&id) {
                    return Err(format!("there is no dialog `{name}`"));
                }
                Ok(())
            }
            Value::Array(items) => items.iter_mut().try_for_each(|v| self.entries(v)),
            other => self.walk(other),
        }
    }
}
