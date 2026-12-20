//! A fingerprint of the compilation cache, to tell a hit from a miss: a
//! package that was compiled adds a file or rewrites one.

use std::path::Path;
use std::time::UNIX_EPOCH;

/// The number of files below `dir`, their sizes and their modification times, folded together.
pub(crate) fn entries(dir: &Path) -> (usize, u128) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return (0, 0);
    };
    let mut total = (0, 0u128);
    for e in read.filter_map(Result::ok) {
        let Ok(meta) = e.metadata() else {
            continue;
        };
        if meta.is_dir() {
            let (n, h) = entries(&e.path());
            total = (total.0 + n, total.1.wrapping_add(h));
        } else {
            let name = e.file_name();
            let name = name.to_string_lossy();
            // Usage statistics change on every hit.
            if name.starts_with('.') || name.ends_with(".stats") {
                continue;
            }
            let age = meta
                .modified()
                .ok()
                .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            total = (
                total.0 + 1,
                total.1.wrapping_add(age ^ u128::from(meta.len())),
            );
        }
    }
    total
}
