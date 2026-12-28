//! Hand-written Rust files must stay short: split a long one into modules. A
//! folder named `generated` is exempt.

use std::fs;
use std::path::Path;

use anyhow::Result;

use crate::files;

/// The longest hand-written Rust file, in lines.
const MAX_FILE_LINES: usize = 250;

pub(super) fn check(root: &Path, dir: &Path, problems: &mut Vec<String>) -> Result<()> {
    for path in files::walk(dir, &["generated", "target"])? {
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let lines = fs::read_to_string(&path)?.lines().count();
        if lines > MAX_FILE_LINES {
            let file = path.strip_prefix(root).unwrap_or(&path);
            problems.push(format!(
                "{} has {lines} lines, more than {MAX_FILE_LINES}: split it into modules",
                file.display()
            ));
        }
    }
    Ok(())
}
