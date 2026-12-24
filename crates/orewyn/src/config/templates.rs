//! The `[templates]` table: named, read-only worlds that temporary worlds copy.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config::settings::ConfigError;
use crate::config::world_table::plugin_id;
use crate::config::worlds::valid_world_id;

/// The `[templates]` table as written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TemplatesFile {
    /// The most stored chunks of one template.
    #[serde(rename = "max-chunks")]
    pub max_chunks: u32,
    /// One table for each template.
    #[serde(flatten)]
    pub entries: BTreeMap<String, TemplateTable>,
}

impl Default for TemplatesFile {
    fn default() -> Self {
        Self {
            max_chunks: 4096,
            entries: BTreeMap::new(),
        }
    }
}

/// `[templates."namespace:name"]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct TemplateTable {
    /// The plugin that provides `orewyn:world-storage/api` and reads the template.
    pub storage: String,
    /// The storage settings, for example the folder of an Anvil world.
    pub path: String,
    /// Load every chunk at start, not on first use.
    pub preload: bool,
}

/// The templates, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateSettings {
    /// The most stored chunks of one template.
    pub max_chunks: usize,
    /// The templates in ID order.
    pub templates: Vec<TemplateDef>,
}

/// One template, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateDef {
    /// The template ID, `namespace:name`.
    pub id: String,
    /// The storage plugin.
    pub storage: String,
    /// The storage settings.
    pub path: String,
    /// Load every chunk at start.
    pub preload: bool,
}

fn bad(reason: String) -> ConfigError {
    ConfigError::Value {
        key: "templates",
        reason,
    }
}

fn check(id: String, t: TemplateTable) -> Result<TemplateDef, ConfigError> {
    if !valid_world_id(&id) {
        return Err(bad(format!(
            "`{id}` is not a template ID (`namespace:name`)"
        )));
    }
    let Some(storage) = plugin_id("templates", &id, "storage", &t.storage)? else {
        return Err(bad(format!("`{id}` has no `storage`")));
    };
    if t.path.is_empty() {
        return Err(bad(format!("`{id}` has no `path` to open")));
    }
    Ok(TemplateDef {
        id,
        storage,
        path: t.path,
        preload: t.preload,
    })
}

pub(crate) fn settings(f: TemplatesFile) -> Result<TemplateSettings, ConfigError> {
    if f.max_chunks == 0 {
        return Err(bad("`max-chunks` must be at least 1".to_owned()));
    }
    Ok(TemplateSettings {
        max_chunks: f.max_chunks as usize,
        templates: f
            .entries
            .into_iter()
            .map(|(id, t)| check(id, t))
            .collect::<Result<_, _>>()?,
    })
}
