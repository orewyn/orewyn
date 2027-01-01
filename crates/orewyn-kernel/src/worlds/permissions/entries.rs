//! What plugins allow and deny to one player
//! ([ADR-3528](../../../../../docs/adr/ADR-3528-plugins-allow-and-deny-permissions-to-players.md)).

use std::collections::{BTreeMap, BTreeSet};

/// The most entries that one plugin has for one player.
const MOST_ENTRIES: usize = 4096;
/// The longest name of an entry, in bytes.
const MAX_NAME: usize = 256;

/// What one plugin allows and denies to a player: each name with whether it is allowed.
/// A name is a permission, or ends in `*` and covers every permission that starts so.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PermissionEntries(BTreeMap<String, bool>);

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
    /// Reads two lists of names, one a line.
    ///
    /// # Errors
    ///
    /// A name that is not valid or in both lists, or too many of them.
    pub fn read(allow: &str, deny: &str) -> Result<Self, String> {
        let mut out = BTreeMap::new();
        let allowed = allow.lines().map(|n| (n, true));
        for (name, value) in allowed.chain(deny.lines().map(|n| (n, false))) {
            if name.is_empty() {
                return Err("the name of a permission is empty".to_owned());
            }
            check(name)?;
            if out.insert(name.to_owned(), value) == Some(!value) {
                return Err(format!("`{name}` is both allowed and denied"));
            }
            if out.len() > MOST_ENTRIES {
                return Err(format!("a player has at most {MOST_ENTRIES} entries"));
            }
        }
        Ok(Self(out))
    }

    /// The entry that decides `name`: how much of the name it holds, and whether it allows.
    fn deciding(&self, name: &str) -> Option<(usize, bool)> {
        if let Some(allowed) = self.0.get(name) {
            return Some((usize::MAX, *allowed));
        }
        let parts = name.rmatch_indices([':', '.']).map(|(at, _)| at + 1);
        parts.chain([0]).find_map(|end| {
            let covering = format!("{}*", name.get(..end)?);
            self.0.get(&covering).map(|allowed| (end, *allowed))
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
        let changed = if entries.0.is_empty() {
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
            let from =
                e.0.range(prefix.to_owned()..)
                    .map(|(name, _)| name.as_str());
            from.take_while(move |name| name.starts_with(prefix))
        })
    }

    /// Whether nothing differs from what the operator level says.
    pub(crate) fn is_empty(&self) -> bool {
        self.said.is_empty() && self.waits.is_empty()
    }

    /// Whether the player has the permission `name`; `None` leaves it to the operator level.
    /// A player who waits has none. Else the entry that holds the most of the name decides,
    /// and of two such a denial.
    pub(crate) fn value(&self, name: &str) -> Option<bool> {
        if !self.waits.is_empty() {
            return Some(false);
        }
        let deciding = self.said.values().filter_map(|e| e.deciding(name));
        let last = deciding.max_by_key(|(held, allowed)| (*held, !*allowed));
        last.map(|(_, allowed)| allowed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(plugins: &[(&str, &str)]) -> PlayerPermissions {
        let mut out = PlayerPermissions::default();
        for (at, (allow, deny)) in plugins.iter().enumerate() {
            let entries = PermissionEntries::read(allow, deny).unwrap();
            assert!(out.set(&format!("test:p{at}"), entries));
        }
        out
    }

    #[test]
    fn the_most_specific_entry_decides() {
        let p = player(&[("*\na:command.warp", "a:command.*\na:command.kit.*")]);
        let cases = [
            ("a:command.warp", Some(true)),
            ("a:command.warp.set", Some(false)),
            ("a:command.kit.give", Some(false)),
            ("a:command", Some(true)),
            ("b:fly", Some(true)),
        ];
        for (name, wanted) in cases {
            assert_eq!(p.value(name), wanted, "{name}");
        }
        assert_eq!(player(&[("a:*", "")]).value("b:fly"), None);
    }

    #[test]
    fn a_denial_wins_over_an_allowance_that_is_as_specific() {
        let p = player(&[("a:fly\nb:*", ""), ("", "a:fly\nb:*"), ("a:fly\nb:x", "")]);
        assert_eq!(p.value("a:fly"), Some(false));
        assert_eq!(p.value("b:y"), Some(false));
        assert_eq!(p.value("b:x"), Some(true));
    }

    #[test]
    fn a_wrong_list_is_refused() {
        let long = "a".repeat(MAX_NAME + 1);
        let many: Vec<String> = (0..=MOST_ENTRIES).map(|n| format!("a:{n}")).collect();
        let wrong = ["a:b*", "a:*.b", "**", "a b", "a\u{202e}", "a\n\nb", &long];
        for allow in wrong.into_iter().chain([many.join("\n").as_str()]) {
            assert!(PermissionEntries::read(allow, "").is_err(), "{allow:?}");
        }
        assert!(PermissionEntries::read("a:b", "a:b").is_err());
        assert!(PermissionEntries::read("", "").is_ok());
    }

    #[test]
    fn a_player_who_waits_has_nothing_until_every_plugin_has_answered() {
        let mut p = player(&[("a:b", "")]);
        p.wait_for(["test:w".to_owned()].into());
        assert_eq!(p.value("a:b"), Some(false));
        assert!(p.set("test:w", PermissionEntries::default()));
        assert_eq!(p.value("a:b"), Some(true));
        assert!(p.keep(&BTreeSet::new()) && p.is_empty());
    }

    #[test]
    fn setting_the_same_again_changes_nothing() {
        let mut p = player(&[("a:b", "")]);
        let again = PermissionEntries::read("a:b", "").unwrap();
        assert!(!p.set("test:p0", again));
        assert!(p.set("test:p0", PermissionEntries::default()));
        assert!(p.is_empty() && !p.set("test:p0", PermissionEntries::default()));
    }
}
