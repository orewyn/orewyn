//! What plugins allow and deny to one player
//! ([ADR-3528](../../../../../docs/adr/ADR-3528-plugins-allow-and-deny-permissions-to-players.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_contracts::Expression;

use super::Expressions;

/// The most entries that one plugin has for one player.
const MOST_ENTRIES: usize = 4096;
/// The most expressions that one plugin has for one player.
const MOST_EXPRESSIONS: usize = 64;
/// The longest name of an entry, in bytes.
const MAX_NAME: usize = 256;

/// What one plugin allows and denies to a player: each name and each expression with whether
/// it is allowed. A name is a permission, or ends in `*` and covers every permission that
/// starts so.
#[derive(Debug, Clone, Default)]
pub struct PermissionEntries {
    names: BTreeMap<String, bool>,
    expressions: BTreeMap<String, (bool, Arc<Expression>)>,
}

impl PartialEq for PermissionEntries {
    fn eq(&self, other: &Self) -> bool {
        let said = |e: &Self| {
            let expressions = e.expressions.iter();
            expressions
                .map(|(t, (a, _))| (t.clone(), *a))
                .collect::<Vec<_>>()
        };
        self.names == other.names && said(self) == said(other)
    }
}

impl Eq for PermissionEntries {}

/// The lines of two lists, each with whether its list allows.
fn lines<'a>(allow: &'a str, deny: &'a str) -> impl Iterator<Item = (&'a str, bool)> {
    let allowed = allow.lines().map(|n| (n, true));
    allowed.chain(deny.lines().map(|n| (n, false)))
}

/// Checks one name: visible ASCII, with `*` for the last part or none.
fn check(name: &str) -> Result<(), String> {
    let shown = name.escape_debug();
    if name.len() > MAX_NAME {
        return Err(format!("the name of a permission is over {MAX_NAME} bytes"));
    }
    if !name.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(format!("`{shown}` is not visible ASCII"));
    }
    let start = name.strip_suffix('*').unwrap_or(name);
    let whole = start.is_empty() || start.ends_with([':', '.']) || start == name;
    if start.contains('*') || !whole {
        return Err(format!(
            "`{shown}`: a `*` stands alone or after a last `:` or `.`"
        ));
    }
    Ok(())
}

impl PermissionEntries {
    /// Reads two lists of names and two of expressions, one a line.
    ///
    /// # Errors
    ///
    /// A name or an expression that is not valid or in both of its lists, or too many.
    pub fn read(
        names: [&str; 2],
        expressions: [&str; 2],
        compiled: &Expressions,
    ) -> Result<Self, String> {
        let mut out = Self::default();
        for (name, value) in lines(names[0], names[1]) {
            if name.is_empty() {
                return Err("the name of a permission is empty".to_owned());
            }
            check(name)?;
            if out.names.insert(name.to_owned(), value) == Some(!value) {
                return Err(format!("`{name}` is both allowed and denied"));
            }
            if out.names.len() > MOST_ENTRIES {
                return Err(format!("a player has at most {MOST_ENTRIES} entries"));
            }
        }
        for (text, value) in lines(expressions[0], expressions[1]) {
            if text.is_empty() {
                return Err("a permission expression is empty".to_owned());
            }
            if let Some((before, _)) = out.expressions.get(text) {
                if *before != value {
                    let shown = text.escape_debug();
                    return Err(format!("`{shown}` is both allowed and denied"));
                }
                continue;
            }
            if out.expressions.len() == MOST_EXPRESSIONS {
                return Err(format!(
                    "a player has at most {MOST_EXPRESSIONS} permission expressions"
                ));
            }
            let expression = compiled.get(text)?;
            out.expressions.insert(text.to_owned(), (value, expression));
        }
        Ok(out)
    }

    fn is_empty(&self) -> bool {
        self.names.is_empty() && self.expressions.is_empty()
    }

    /// The entry that decides `name`, as its rank and whether it allows. The name itself
    /// goes first, then an expression that matches it, then the `*` that holds the most of it.
    fn deciding(&self, name: &str) -> Option<(usize, bool)> {
        if let Some(allowed) = self.names.get(name) {
            return Some((usize::MAX, *allowed));
        }
        let matching = self.expressions.values();
        let mut matching = matching.filter(|(_, e)| e.matches(name)).peekable();
        if matching.peek().is_some() {
            return Some((usize::MAX - 1, matching.all(|(allowed, _)| *allowed)));
        }
        self.covering(name)
    }

    /// The `*` entry that holds the most of `name`.
    fn covering(&self, name: &str) -> Option<(usize, bool)> {
        let parts = name.rmatch_indices([':', '.']).map(|(at, _)| at + 1);
        parts.chain([0]).find_map(|end| {
            let covering = format!("{}*", name.get(..end)?);
            self.names.get(&covering).map(|allowed| (end, *allowed))
        })
    }
}

/// What every plugin allows and denies to a player.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerPermissions {
    said: BTreeMap<String, PermissionEntries>,
    /// The plugins that have yet to set the player's permissions. While one is left, the
    /// player has none
    /// ([ADR-3531](../../../../../docs/adr/ADR-3531-a-player-waits-for-the-permission-plugin.md)).
    waits: BTreeSet<String>,
}

impl PlayerPermissions {
    /// Replaces the entries of a plugin, which ends the wait for it; whether something changed.
    pub(crate) fn set(&mut self, plugin: &str, entries: PermissionEntries) -> bool {
        let answered = self.waits.remove(plugin);
        let changed = if entries.is_empty() {
            self.said.remove(plugin).is_some()
        } else {
            let before = self.said.insert(plugin.to_owned(), entries);
            before.as_ref() != self.said.get(plugin)
        };
        answered || changed
    }

    /// Waits for these plugins to set the player's permissions.
    pub(crate) fn wait_for(&mut self, plugins: BTreeSet<String>) {
        self.waits = plugins;
    }

    /// The plugins that the player waits for.
    pub(crate) const fn waits(&self) -> &BTreeSet<String> {
        &self.waits
    }

    /// Drops what was said by, and awaited from, plugins other than these; whether that
    /// changed something.
    pub(crate) fn keep(&mut self, plugins: &BTreeSet<String>) -> bool {
        let before = self.said.len() + self.waits.len();
        self.said.retain(|plugin, _| plugins.contains(plugin));
        self.waits.retain(|plugin| plugins.contains(plugin));
        before != self.said.len() + self.waits.len()
    }

    /// The names of the entries of every plugin that start with `prefix`.
    pub(crate) fn names_under<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = &'a str> {
        self.said.values().flat_map(move |e| {
            let from = e
                .names
                .range(prefix.to_owned()..)
                .map(|(name, _)| name.as_str());
            from.take_while(move |name| name.starts_with(prefix))
        })
    }

    /// The expressions of every plugin that can match a name that starts with `prefix`,
    /// each with whether it allows.
    pub(crate) fn expressions_under<'a>(
        &'a self,
        prefix: &'a str,
    ) -> impl Iterator<Item = (&'a str, bool)> {
        let all = self.said.values().flat_map(|e| &e.expressions);
        let can = all
            .filter(move |(_, (_, e))| e.fixed.starts_with(prefix) || prefix.starts_with(&e.fixed));
        can.map(|(text, (allowed, _))| (text.as_str(), *allowed))
    }

    /// Whether nothing differs from what the operator level says.
    pub(crate) fn is_empty(&self) -> bool {
        self.said.is_empty() && self.waits.is_empty()
    }

    /// Whether the player has the permission `name`; `None` leaves it to the operator level.
    /// A player who waits has none. Else a name goes before an expression and an expression
    /// before a `*`, of two `*` the one that holds the most, and of two alike a denial.
    pub(crate) fn value(&self, name: &str) -> Option<bool> {
        self.decide(|e| e.deciding(name))
    }

    /// What [`Self::value`] says of a name below `prefix` that no name and no expression of
    /// an entry covers.
    pub(crate) fn value_of_the_rest(&self, prefix: &str) -> Option<bool> {
        // No name has a control character, so only a `*` covers this one.
        let unnamed = format!("{prefix}\u{1}");
        self.decide(|e| e.covering(&unnamed))
    }

    fn decide(&self, of: impl Fn(&PermissionEntries) -> Option<(usize, bool)>) -> Option<bool> {
        if !self.waits.is_empty() {
            return Some(false);
        }
        let deciding = self.said.values().filter_map(of);
        let last = deciding.max_by_key(|(rank, allowed)| (*rank, !*allowed));
        last.map(|(_, allowed)| allowed)
    }
}

#[cfg(test)]
mod tests;
