//! Which migrations to apply, decided from what the history table holds.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use orewyn_shared::world::db::Migration;
use sha2::{Digest as _, Sha256};

use crate::plugin::host::db::error::Error;
use crate::plugin::host::db::url::Kind;

/// A row of the history table.
pub(super) struct Applied {
    pub(super) version: i64,
    pub(super) checksum: String,
    /// `false` while it runs; a row that stays so failed half way.
    pub(super) done: bool,
}

/// A migration to apply, with the text for this database.
pub(super) struct Step<'a> {
    pub(super) version: i64,
    pub(super) name: &'a str,
    pub(super) sql: &'a str,
    pub(super) checksum: String,
}

fn text(m: &Migration, kind: Kind) -> &str {
    let own = match kind {
        Kind::Sqlite => &m.sql.sqlite,
        Kind::MySql => &m.sql.mysql,
        Kind::Postgres => &m.sql.postgres,
    };
    own.as_deref().unwrap_or(&m.sql.any)
}

/// The same on every machine, whatever its line endings.
fn checksum(sql: &str) -> String {
    let mut hash = Sha256::new();
    for line in sql.trim().lines() {
        hash.update(line.trim_end());
        hash.update(*b"\n");
    }
    let mut hex = String::with_capacity(64);
    for byte in hash.finalize() {
        // A write to a `String` cannot fail.
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

fn refuse(reason: String) -> Error {
    Error::Migration(reason)
}

/// The migrations still to apply, in order.
///
/// Refuses, so that nothing runs on a schema that nobody described: an edited
/// migration, one that failed half way, one older than the newest applied, and
/// a database that a newer version of the plugin has changed.
pub(super) fn plan<'a>(
    migrations: &'a [Migration],
    applied: &[Applied],
    kind: Kind,
) -> Result<Vec<Step<'a>>, Error> {
    let mut known = BTreeMap::new();
    for m in migrations {
        if m.version == 0 || known.insert(i64::from(m.version), m).is_some() {
            return Err(refuse(format!(
                "version {} of `{}` is zero or used twice",
                m.version, m.name
            )));
        }
    }
    let mut newest = 0;
    for row in applied {
        let version = row.version;
        let m = known.remove(&version).ok_or_else(|| {
            refuse(format!(
                "the database has version {version}, which this plugin does not have: a newer version of the plugin changed it"
            ))
        })?;
        if !row.done {
            return Err(refuse(format!(
                "`{}` (version {version}) failed half way; repair the tables, then delete its history row",
                m.name
            )));
        }
        if checksum(text(m, kind)) != row.checksum {
            return Err(refuse(format!(
                "`{}` (version {version}) changed after it was applied; add a new migration instead",
                m.name
            )));
        }
        newest = newest.max(version);
    }
    known
        .into_iter()
        .map(|(version, m)| {
            if version < newest {
                return Err(refuse(format!(
                    "`{}` (version {version}) is older than the applied version {newest}; give it a higher one",
                    m.name
                )));
            }
            let sql = text(m, kind);
            if sql.trim().is_empty() {
                return Err(refuse(format!("`{}` has no SQL for this database", m.name)));
            }
            Ok(Step {
                version,
                name: &m.name,
                sql,
                checksum: checksum(sql),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use orewyn_shared::world::db::Sql;

    use super::*;

    fn migration(version: u32, sql: &str) -> Migration {
        Migration {
            version,
            name: format!("m{version}"),
            sql: Sql {
                any: sql.to_owned(),
                ..Sql::default()
            },
        }
    }

    fn row(version: i64, sql: &str, done: bool) -> Applied {
        Applied {
            version,
            checksum: checksum(sql),
            done,
        }
    }

    fn why(migrations: &[Migration], applied: &[Applied]) -> String {
        match plan(migrations, applied, Kind::Sqlite) {
            Ok(steps) => format!("{:?}", steps.iter().map(|s| s.version).collect::<Vec<_>>()),
            Err(e) => e.to_string(),
        }
    }

    #[test]
    fn only_new_migrations_run_and_a_changed_history_is_refused() {
        let all = [migration(2, "b"), migration(1, "a")];
        assert_eq!(why(&all, &[]), "[1, 2]");
        assert_eq!(why(&all, &[row(1, "a\r\n", true)]), "[2]");
        assert!(why(&all, &[row(1, "x", true)]).contains("changed after"));
        assert!(why(&all, &[row(1, "a", false)]).contains("half way"));
        assert!(why(&all, &[row(3, "c", true)]).contains("newer version"));
        assert!(why(&all, &[row(2, "b", true)]).contains("older than"));
        assert!(why(&[migration(1, "a"), migration(1, "b")], &[]).contains("twice"));
    }
}
