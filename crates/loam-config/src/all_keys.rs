//! Every config key in file order, and its default.

use crate::keys::{INSTANCE_KEYS, Key};

const COUNT: usize = INSTANCE_KEYS.len() + crate::admin::KEYS.len();

const fn joined() -> [Key; COUNT] {
    let mut all = [Key { name: "", doc: "" }; COUNT];
    let mut i = 0;
    while i < COUNT {
        all[i] = if i < INSTANCE_KEYS.len() {
            INSTANCE_KEYS[i]
        } else {
            crate::admin::KEYS[i - INSTANCE_KEYS.len()]
        };
        i += 1;
    }
    all
}

const ALL_KEYS: [Key; COUNT] = joined();

/// Every key, in file order.
pub const KEYS: &[Key] = &ALL_KEYS;

/// The default of a key as TOML text. A key of a table is `table.key`.
#[must_use]
pub fn default_of(name: &str) -> Option<String> {
    let table = toml::Table::try_from(crate::ConfigFile::default()).ok()?;
    let mut value = toml::Value::Table(table);
    for part in name.split('.') {
        value = value.as_table()?.get(part)?.clone();
    }
    Some(value.to_string())
}
