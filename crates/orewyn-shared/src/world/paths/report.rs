//! `reports/path.json` as the extractor writes it, before any tag.

use alloc::string::String;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

/// Path type, top, air, land, water, dry and solid.
pub type PathRow = (String, f64, bool, bool, bool, bool, bool);

/// The rows of the path report, and the row of each block state.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct PathReport {
    /// The kinds of block that the states share.
    pub kinds: Vec<PathRow>,
    /// The kind of each block state.
    pub states: Vec<usize>,
}
