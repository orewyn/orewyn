//! The free space of the disk that a world is on.

use std::path::Path;

/// The bytes that the instance's user can still write on the disk of `path`, or of its
/// closest parent that exists. `None` if the system cannot say.
pub(crate) fn usable(path: &Path) -> Option<u64> {
    let found = path.ancestors().find_map(|p| {
        let p = if p.as_os_str().is_empty() {
            Path::new(".")
        } else {
            p
        };
        rustix::fs::statvfs(p).ok()
    })?;
    Some(found.f_bavail.saturating_mul(found.f_frsize))
}
