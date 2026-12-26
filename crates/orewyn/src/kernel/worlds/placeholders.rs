//! The placeholders that plugins set for players
//! ([ADR-0378](../../../../../docs/adr/ADR-0378-placeholders.md)).

use std::collections::BTreeMap;

use crate::plugin::contracts::Handle;

use super::{Op, Sender, Worlds, lock_err};
use crate::kernel::store::EntityId;

const MAX_NAME: usize = 64;
const MAX_VALUE: usize = 256;
const MAX_NAMES: usize = 64;
const MAX_KEYS: usize = 64;

/// The values of each player, by `<plugin ID>/<name>`.
pub(super) type Placeholders = imbl::OrdMap<EntityId, BTreeMap<String, String>>;

fn checked_name(name: &str) -> Result<(), String> {
    let allowed = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || b"_-./".contains(&c);
    if (1..=MAX_NAME).contains(&name.len()) && name.bytes().all(allowed) {
        Ok(())
    } else {
        Err(format!(
            "a placeholder name is 1 to {MAX_NAME} of a-z, 0-9, `_`, `-`, `.` and `/`"
        ))
    }
}

impl Worlds {
    /// Asks to set, or with `None` to remove, a placeholder of the sending plugin.
    ///
    /// # Errors
    ///
    /// A stale handle, a name or a value that is not allowed.
    pub fn set_placeholder(
        &self,
        by: &Sender<'_>,
        player: Handle,
        name: &str,
        value: Option<&str>,
    ) -> Result<(), String> {
        let entity = self.player(player)?;
        checked_name(name)?;
        if value.is_some_and(|v| v.len() > MAX_VALUE || v.chars().any(char::is_control)) {
            return Err(format!(
                "a placeholder value is one line of at most {MAX_VALUE} bytes"
            ));
        }
        let op = Op::Placeholder {
            plugin: by.plugin.to_owned(),
            entity,
            name: name.to_owned(),
            value: value.map(str::to_owned),
        };
        self.push(by, op)
    }

    /// The answer of `host:placeholders/read.get`.
    ///
    /// # Errors
    ///
    /// A stale handle, or too many keys.
    pub fn placeholders(&self, player: Handle, keys: &str) -> Result<String, String> {
        let entity = self.player(player)?;
        if keys.lines().count() > MAX_KEYS {
            return Err(format!("one call reads at most {MAX_KEYS} placeholders"));
        }
        let all = self.placeholders.read().map_err(|_| lock_err())?;
        let own = all.get(&entity);
        let lines = keys.lines().map(|key| {
            let value = own.and_then(|values| values.get(key));
            value.map_or_else(String::new, |v| format!("={v}"))
        });
        Ok(lines.collect::<Vec<_>>().join("\n"))
    }

    /// Applies one change, when the kernel takes the queue.
    pub(crate) fn apply_placeholder(
        &self,
        plugin: &str,
        entity: EntityId,
        name: &str,
        value: Option<String>,
    ) {
        let Ok(mut all) = self.placeholders.write() else {
            return;
        };
        let key = format!("{plugin}/{name}");
        let Some(value) = value else {
            if let Some(values) = all.get_mut(&entity) {
                values.remove(&key);
            }
            return;
        };
        let values = all.entry(entity).or_default();
        let own = format!("{plugin}/");
        let full = !values.contains_key(&key)
            && values.keys().filter(|k| k.starts_with(&own)).count() >= MAX_NAMES;
        if full {
            tracing::warn!(
                plugin.id = plugin,
                "a placeholder was dropped: {MAX_NAMES} are set"
            );
        } else {
            values.insert(key, value);
        }
    }

    /// Takes away every placeholder of a plugin that stops running.
    pub(crate) fn drop_placeholders(&self, plugin: &str) {
        let own = format!("{plugin}/");
        if let Ok(mut all) = self.placeholders.write() {
            let held: Vec<EntityId> = all.keys().copied().collect();
            for player in held {
                if let Some(values) = all.get_mut(&player) {
                    values.retain(|key, _| !key.starts_with(&own));
                }
            }
        }
    }

    /// Takes away the placeholders of a player who left.
    pub(super) fn forget_placeholders(&self, entity: EntityId) {
        if let Ok(mut all) = self.placeholders.write() {
            all.remove(&entity);
        }
    }
}
