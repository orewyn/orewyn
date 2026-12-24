//! What pathfinding sees in each block state, from the report that
//! `cargo xtask extract-data` writes with the server's own classes
//! (`reports/path.json`).

use super::{PathBlock, PathType};

/// Why the path report could not be read.
#[derive(Debug, thiserror::Error)]
pub enum PathStatesError {
    /// The report is not the JSON that the extractor writes.
    #[error("the path report is malformed: {0}")]
    Json(#[from] serde_json::Error),
    /// The report names a path type that pathfinding does not know.
    #[error("the path report names the unknown path type {0}")]
    Type(String),
    /// A state names a kind that the report does not have.
    #[error("block state {0} names a kind that the path report does not have")]
    NoKind(usize),
}

/// Path type, top, air, land, water, dry and solid.
type Row = (String, f64, bool, bool, bool, bool, bool);

#[derive(serde::Deserialize)]
struct Report {
    kinds: Vec<Row>,
    states: Vec<usize>,
}

/// The [`PathBlock`] of every block state.
#[derive(Debug, Clone)]
pub struct PathStates(Vec<PathBlock>);

fn block_of(row: &Row) -> Result<PathBlock, PathStatesError> {
    let (ref name, top, air, land, water, dry, solid) = *row;
    let kind = PathType::named(name).ok_or_else(|| PathStatesError::Type(name.clone()))?;
    Ok(PathBlock {
        kind,
        top,
        air,
        land,
        water,
        dry,
        solid,
    })
}

impl PathStates {
    /// Reads `reports/path.json`.
    ///
    /// # Errors
    ///
    /// The report is malformed.
    pub fn from_report(json: &str) -> Result<Self, PathStatesError> {
        let report: Report = serde_json::from_str(json)?;
        let kinds = report
            .kinds
            .iter()
            .map(block_of)
            .collect::<Result<Vec<_>, _>>()?;
        let states = report.states.iter().enumerate();
        states
            .map(|(state, &kind)| {
                let found = kinds.get(kind).copied();
                found.ok_or(PathStatesError::NoKind(state))
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// The block of a state; air for an unknown one.
    #[must_use]
    pub fn block(&self, state: u32) -> PathBlock {
        usize::try_from(state)
            .ok()
            .and_then(|s| self.0.get(s))
            .copied()
            .unwrap_or(PathBlock::AIR)
    }
}
