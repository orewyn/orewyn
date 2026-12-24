use crate::plugin::host::db::error::Error;

/// Which database a URL names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A `SQLite` file.
    Sqlite,
    /// `MySQL` or `MariaDB`.
    MySql,
    /// `PostgreSQL`.
    Postgres,
}

impl Kind {
    /// The kind that the scheme of `url` names.
    ///
    /// # Errors
    ///
    /// A scheme that no backend takes.
    pub fn of(url: &str) -> Result<Self, Error> {
        match url.split_once(':').map(|(scheme, _)| scheme) {
            Some("sqlite") => Ok(Self::Sqlite),
            Some("mysql" | "mariadb") => Ok(Self::MySql),
            Some("postgres" | "postgresql") => Ok(Self::Postgres),
            _ => Err(Error::Url),
        }
    }
}
