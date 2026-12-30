//! Building the registry from the reports.

use std::collections::BTreeMap;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{BlockEntry, StateRegistry, flag, new_block_entity};
use crate::vanilla::worldgen::data::DataError;

impl StateRegistry {
    /// Reads the registry from `vanilla_dir/reports`.
    ///
    /// # Errors
    /// When a report is missing or malformed.
    pub fn load(vanilla_dir: &Path) -> Result<Self, DataError> {
        crate::extraction::check(vanilla_dir)?;
        let reports = vanilla_dir.join("reports");
        Self::from_reports(
            read(&reports, "blocks.json")?,
            &read(&reports, "block_flags.json")?,
            &read(&reports, "block_classes.json")?,
            &read(&reports, "block_entities.json")?,
        )
    }

    /// The registry of the four reports, already read.
    pub(in crate::worldgen::features) fn from_reports(
        report: BTreeMap<String, BlockEntry>,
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
        for (name, entry) in report {
            let index = u32::try_from(blocks.len()).map_err(|_| DataError::invalid("blocks"))?;
            let info = entry.record(name.clone(), index, &mut states);
            classes.push(
                class_report[&name]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c.as_str().map(str::to_owned))
                    .collect(),
            );
            block_entities.push(new_block_entity(&entity_report[&name])?);
            by_name.insert(name, blocks.len());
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

/// Reads the report `name` of `reports`.
fn read<T: DeserializeOwned>(reports: &Path, name: &str) -> Result<T, DataError> {
    let path = reports.join(name);
    let text = std::fs::read_to_string(&path).map_err(|source| DataError::Read {
        path: path.clone(),
        source,
    })?;
    serde_json::from_str(&text).map_err(|source| DataError::Parse { path, source })
}
