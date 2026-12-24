//! The file that keeps the runs of `pregenerate` over a restart.

use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;

use crate::model::pregen::{Run, SavedRuns};
use crate::storage::write_atomic;

/// A JSON object of the runs, by world. No runs: no file.
#[derive(Debug)]
pub(crate) struct RunsFile(pub PathBuf);

impl SavedRuns for RunsFile {
    fn read(&self) -> io::Result<BTreeMap<String, Run>> {
        match std::fs::read(&self.0) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(e),
        }
    }

    fn write(&self, runs: &BTreeMap<String, Run>) -> io::Result<()> {
        if runs.is_empty() {
            return match std::fs::remove_file(&self.0) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        write_atomic(&self.0, &serde_json::to_vec_pretty(runs)?)
    }
}
