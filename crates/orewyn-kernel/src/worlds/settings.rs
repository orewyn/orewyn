//! The settings that the config gives each plugin
//! ([ADR 0116](../../../../docs/adr/0116-plugin-settings.md)).

use std::collections::BTreeMap;

use super::Worlds;

impl Worlds {
    /// Replaces the settings of every plugin ID.
    pub fn set_plugin_values(&self, values: BTreeMap<String, BTreeMap<String, String>>) {
        if let Ok(mut v) = self.values.write() {
            *v = values;
        }
    }

    /// The settings that a plugin reads: its own table, then the tables of
    /// its parent IDs for keys that it does not set
    /// (`acme:guard/fly` reads `acme:guard` too).
    #[must_use]
    pub fn plugin_values(&self, plugin: &str) -> BTreeMap<String, String> {
        let Ok(all) = self.values.read() else {
            return BTreeMap::new();
        };
        let mut out = BTreeMap::new();
        let mut id = plugin;
        loop {
            for (k, v) in all.get(id).into_iter().flatten() {
                out.entry(k.clone()).or_insert_with(|| v.clone());
            }
            match id.rsplit_once('/') {
                Some((parent, _)) => id = parent,
                None => return out,
            }
        }
    }
}
