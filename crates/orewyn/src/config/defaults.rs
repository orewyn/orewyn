//! A documented key and its default.

/// One config key and what it does. Types and defaults come from
/// [`crate::config::ConfigFile::default`].
#[derive(Debug, Clone, Copy)]
pub struct Key {
    /// The TOML key.
    pub name: &'static str,
    /// What it does.
    pub doc: &'static str,
}

/// The default of a key as TOML text. A key of a table is `table.key`.
#[must_use]
pub fn default_of(name: &str) -> Option<String> {
    let table = toml::Table::try_from(crate::config::ConfigFile::default()).ok()?;
    let mut value = toml::Value::Table(table);
    for part in name.split('.') {
        value = value.as_table()?.get(part)?.clone();
    }
    Some(value.to_string())
}
