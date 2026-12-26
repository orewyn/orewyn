//! A copy of a `SQLite` database that is in use, for a backup.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{ConnectOptions as _, Connection as _};

use super::url::Kind;
use crate::storage::file::private_options;

/// The file of a `sqlite:` URL; `None` for another database and for one in memory.
#[must_use]
pub fn sqlite_file(url: &str) -> Option<PathBuf> {
    if Kind::of(url).ok()? != Kind::Sqlite || url.contains(":memory:") || url.contains("=memory") {
        return None;
    }
    let options: SqliteConnectOptions = url.parse().ok()?;
    Some(options.get_filename().to_path_buf())
}

/// Writes what the database `from` holds now into the new file `to`, while others write it.
/// It blocks, so it is for a thread outside the runtime.
///
/// # Errors
///
/// The database cannot be read, or the file cannot be written.
pub fn sqlite_snapshot(from: &Path, to: &Path) -> io::Result<()> {
    // `VACUUM INTO` fills an empty file and keeps its mode.
    private_options().create_new(true).open(to)?;
    let to = to
        .to_str()
        .ok_or_else(|| io::Error::other(format!("{} is not UTF-8", to.display())))?;
    let options = SqliteConnectOptions::new()
        .filename(from)
        .busy_timeout(Duration::from_secs(30));
    let copy = async {
        let mut connection = options.connect().await?;
        sqlx::query("VACUUM INTO ?")
            .bind(to)
            .execute(&mut connection)
            .await?;
        connection.close().await
    };
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(copy)
        .map_err(|e| io::Error::other(format!("{}: {e}", from.display())))
}
