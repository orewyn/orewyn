//! Building the registry from the reports.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use super::{StateRegistry, flag, new_block_entity, read_block};
use crate::vanilla::worldgen::data::DataError;

impl StateRegistry {
    /// Reads the registry from `vanilla_dir/reports`.
    ///
    /// # Errors
    /// When a report is missing or malformed.
    pub fn load(vanilla_dir: &Path) -> Result<Self, DataError> {
        let read = |name: &str| -> Result<Value, DataError> {
            let path = vanilla_dir.join("reports").join(name);
            let text = std::fs::read_to_string(&path).map_err(|source| DataError::Read {
                path: path.clone(),
                source,
            })?;
            serde_json::from_str(&text).map_err(|source| DataError::Parse { path, source })
        };
        crate::extraction::check(vanilla_dir)?;
        Self::from_reports(
            &read("blocks.json")?,
            &read("block_flags.json")?,
            &read("block_classes.json")?,
            &read("block_entities.json")?,
        )
    }

    /// The registry of the four reports, already read.
    pub(in crate::vanilla::worldgen::features) fn from_reports(
        report: &Value,
        flags: &Value,
        class_report: &Value,
        entity_report: &Value,
    ) -> Result<Self, DataError> {
        let flags: Vec<u64> = flags
            .as_array()
            .ok_or_else(|| DataError::invalid("block_flags.json"))?
            .iter()
            .map(|v| v.as_u64().unwrap_or(0))
            .collect();
        let mut blocks = Vec::new();
        let mut classes = Vec::new();
        let mut block_entities = Vec::new();
        let mut by_name = BTreeMap::new();
        let mut states = vec![(0, Vec::new()); flags.len()];
        let object = report
            .as_object()
            .ok_or_else(|| DataError::invalid("blocks.json"))?;
        let mut names: Vec<&String> = object.keys().collect();
        names.sort();
        for name in names {
            let index = u32::try_from(blocks.len()).map_err(|_| DataError::invalid("blocks"))?;
            let info = read_block(name, &object[name], index, &mut states)?;
            classes.push(
                class_report[name]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c.as_str().map(str::to_owned))
                    .collect(),
            );
            block_entities.push(new_block_entity(&entity_report[name])?);
            by_name.insert(name.clone(), blocks.len());
            blocks.push(info);
        }
        // An extract from before 2026-12-23 marked no state as lava, so features took lava for
        // water. Refuse it rather than generate a different world.
        if !flags.iter().any(|f| f & flag::LAVA != 0) {
            return Err(DataError::invalid(
                "block_flags.json marks no lava: run `cargo xtask extract-data` again",
            ));
        }
        Ok(Self {
            blocks,
            by_name,
            states,
            flags,
            classes,
            block_entities,
            by_text: std::sync::Mutex::default(),
        })
    }
}
