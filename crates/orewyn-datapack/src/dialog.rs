//! A dialog of the packs, ready to be shown on its own. A client knows only the dialogs
//! of the registry, so each dialog of a pack that another names is put in its place.

use serde_json::Value;

use crate::Packs;

/// The longest file of one dialog.
const MAX_FILE: u64 = 256 << 10;
/// The most dialogs that one dialog holds with itself.
const MAX_DIALOGS: usize = 32;
/// The deepest that dialogs nest.
const MAX_DEPTH: usize = 4;

struct Inline<'a> {
    packs: &'a Packs,
    /// Whether the client knows a dialog or a tag of dialogs by this ID.
    known: &'a dyn Fn(&str) -> bool,
    /// The dialogs that are open around the one that is read.
    open: Vec<String>,
    held: usize,
}

/// `name` with its namespace.
fn full(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

impl Packs {
    /// The dialog `name` of the packs, with every dialog of the packs that it leads to in
    /// it; `None` if no pack gives it. `known` says whether the client knows a name.
    #[must_use]
    pub fn dialog(
        &self,
        name: &str,
        known: &dyn Fn(&str) -> bool,
    ) -> Option<Result<Value, String>> {
        let mut inline = Inline {
            packs: self,
            known,
            open: Vec::new(),
            held: 0,
        };
        inline.read(&full(name))
    }
}

impl Inline<'_> {
    fn read(&mut self, name: &str) -> Option<Result<Value, String>> {
        let (space, path) = name.split_once(':')?;
        let file = format!("data/{space}/dialog/{path}.json");
        let top = self.packs.copies(&file).checked_sub(1)?;
        let bytes = self.packs.read_copy(&file, top, MAX_FILE)?;
        Some(self.parsed(name, bytes))
    }

    fn parsed(&mut self, name: &str, bytes: std::io::Result<Vec<u8>>) -> Result<Value, String> {
        let why = |e: &dyn std::fmt::Display| format!("the dialog `{name}`: {e}");
        if self.open.iter().any(|o| o == name) {
            return Err(why(&"it leads back to itself"));
        }
        self.held += 1;
        if self.open.len() >= MAX_DEPTH || self.held > MAX_DIALOGS {
            return Err(why(&"it holds too many dialogs"));
        }
        let bytes = bytes.map_err(|e| why(&e))?;
        let mut dialog: Value = serde_json::from_slice(&bytes).map_err(|e| why(&e))?;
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

    /// Puts the dialogs in that `value` names.
    fn walk(&mut self, value: &mut Value) -> Result<(), String> {
        match value {
            Value::Array(items) => items.iter_mut().try_for_each(|v| self.walk(v)),
            Value::Object(map) => {
                let is = |key: &str, what: &str| {
                    let found = map.get(key).and_then(Value::as_str);
                    found.is_some_and(|f| full(f) == full(what))
                };
                // A button's action, a click on a text, and the list of dialogs.
                let named = if is("type", "show_dialog") || is("action", "show_dialog") {
                    Some("dialog")
                } else if is("type", "dialog_list") {
                    Some("dialogs")
                } else {
                    None
                };
                for (key, child) in map.iter_mut() {
                    if Some(key.as_str()) == named {
                        self.reference(child)?;
                    } else {
                        self.walk(child)?;
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// A value that names a dialog: an ID, a tag, a dialog, or a list of them.
    fn reference(&mut self, value: &mut Value) -> Result<(), String> {
        match value {
            Value::String(name) => {
                let (tag, id) = name
                    .strip_prefix('#')
                    .map_or((false, name.as_str()), |id| (true, id));
                let id = full(id);
                if !tag && let Some(found) = self.read(&id) {
                    *value = found?;
                } else if !(self.known)(&if tag { format!("#{id}") } else { id }) {
                    return Err(format!("there is no dialog `{name}`"));
                }
                Ok(())
            }
            Value::Array(items) => items.iter_mut().try_for_each(|v| self.reference(v)),
            other => self.walk(other),
        }
    }
}
