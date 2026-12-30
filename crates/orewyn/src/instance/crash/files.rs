//! The files of a report.

use std::io::{self, BufWriter, Write as _};
use std::path::Path;

use super::MAX_REPLAY_BYTES;
use crate::instance::redact;
use crate::storage::file::private_options;

pub(super) fn copy(from: &Path, to: &Path) -> anyhow::Result<usize> {
    let size = std::fs::metadata(from)?.len();
    anyhow::ensure!(
        size <= MAX_REPLAY_BYTES,
        "the recording has {size} bytes, over the limit of {MAX_REPLAY_BYTES}"
    );
    let bytes = std::fs::read(from)?;
    let mut out = BufWriter::new(private_file(to)?);
    let ticks = crate::kernel::replay::rewrite(&bytes, &mut out, redact::replay)?;
    out.flush()?;
    Ok(ticks)
}

/// A new file that only the instance's user can read.
pub(crate) fn private_file(path: &Path) -> io::Result<std::fs::File> {
    private_options().create_new(true).open(path)
}
