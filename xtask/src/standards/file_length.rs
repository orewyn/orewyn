//! Hand-written Rust files must stay short: split a long one into modules. A
//! folder named `generated` is exempt.

use std::fs;
use std::path::Path;

use anyhow::Result;

/// The longest hand-written Rust file, in lines.
const MAX_FILE_LINES: usize = 250;

pub(super) fn check(root: &Path, dir: &Path, problems: &mut Vec<String>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            let name = path.file_name().and_then(|n| n.to_str());
            if !matches!(name, Some("generated" | "target")) {
                check(root, &path, problems)?;
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            let lines = fs::read_to_string(&path)?.lines().count();
            if lines > MAX_FILE_LINES {
                let file = path.strip_prefix(root).unwrap_or(&path);
                problems.push(format!(
                    "{} has {lines} lines, more than {MAX_FILE_LINES}: split it into modules",
                    file.display()
                ));
            }
        }
    }
    Ok(())
}
