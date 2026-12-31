//! What the reports and the data say about fire.

use std::collections::BTreeMap;

use serde_json::Value;

/// The odds of each block that fire can catch.
pub(super) fn flammable(rows: &BTreeMap<String, Value>) -> BTreeMap<String, (u32, u32)> {
    let odds = |v: &Value| u32::try_from(v.as_u64().unwrap_or(0)).unwrap_or(0);
    rows.iter()
        .map(|(name, v)| (name.clone(), (odds(&v[0]), odds(&v[1]))))
        .collect()
}
