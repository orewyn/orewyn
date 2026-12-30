//! The files of a folder of the vanilla data.

use std::io;
use std::path::Path;

/// The `.json` files under `dir`, each named `prefix/<path>`, in name order.
pub(crate) fn walk(
    dir: &Path,
    prefix: &str,
    out: &mut Vec<(String, std::path::PathBuf)>,
) -> io::Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    let mut entries = std::fs::read_dir(dir)?
        .map(|e| Ok(e?.path()))
        .collect::<io::Result<Vec<_>>>()?;
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = format!("{prefix}/{name}");
        if path.is_dir() {
            walk(&path, &name, out)?;
        } else {
            out.push((name, path));
        }
    }
    Ok(())
}
