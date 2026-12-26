//! What in the config file is secret, and writing a file that will hold one.

use std::io::{self, Write as _};
use std::path::Path;

use crate::config::ConfigFile;

/// Whether the file itself holds a password or a secret.
pub(crate) fn in_file(f: &ConfigFile) -> bool {
    !f.rcon.password.is_empty()
        || !f.management.secret.is_empty()
        || (f.database.url_env.is_empty() && has_password(&f.database.url))
}

/// Whether a database URL carries a password, before the host or as a parameter.
fn has_password(url: &str) -> bool {
    let in_authority = url.split_once("://").is_some_and(|(_, rest)| {
        let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
        authority
            .rsplit_once('@')
            .is_some_and(|(user, _)| user.contains(':'))
    });
    in_authority || url.contains("password=")
}

/// Writes `text` to `path`. A new file is readable by its owner only, since an
/// admin puts passwords into it; a file that exists keeps its mode.
///
/// # Errors
///
/// Fails if the file cannot be written.
pub fn write_private(path: &Path, text: &str) -> io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    // ponytail: on Windows the file takes the folder's access list; set an
    // owner-only list there when Windows hosting needs it.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::has_password;

    #[test]
    fn only_a_url_with_a_password_has_one() {
        for url in [
            "postgres://orewyn:hunter2@db/orewyn",
            "mysql://db/orewyn?user=orewyn&password=hunter2",
        ] {
            assert!(has_password(url), "{url}");
        }
        for url in ["sqlite:orewyn.db", "postgres://orewyn@db/a:b@c"] {
            assert!(!has_password(url), "{url}");
        }
    }
}
