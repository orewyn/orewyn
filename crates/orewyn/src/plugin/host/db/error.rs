/// Why the database did not do what was asked.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The URL names no database this build supports.
    #[error(
        "the database url must start with `sqlite:`, `mysql:`, `mariadb:`, `postgres:` or `postgresql:`"
    )]
    Url,
    /// A prefix, suffix, schema or table name that is not allowed.
    #[error("{0}")]
    Name(String),
    /// `SQLite` text that could reach a file other than the database.
    #[error("{0} is refused: it could reach a file outside the database")]
    Refused(String),
    /// The database refused.
    #[error("database: {0}")]
    Sql(#[from] sqlx::Error),
    /// A statement did not change the number of rows that it expected.
    #[error("statement {index} changed {changed} rows, not {expected}; the batch was rolled back")]
    Expected {
        /// The position in the batch, from 0.
        index: usize,
        /// What it asked for.
        expected: u64,
        /// What happened.
        changed: u64,
    },
    /// A column that has no [`crate::plugin::host::db::Value`] form.
    #[error("column `{column}` has type {kind}, which has no value form; cast it in the query")]
    Column {
        /// The column name.
        column: String,
        /// The database's name of the type.
        kind: String,
    },
    /// More rows or bytes than one reply may hold.
    #[error("the result is over the limit of {0}")]
    TooLarge(&'static str),
    /// The migrations do not match the database.
    #[error("migration: {0}")]
    Migration(String),
}

impl Error {
    /// The class of the failure, for `error.type`.
    pub(super) const fn class(&self) -> &'static str {
        match self {
            Self::Url | Self::Name(_) | Self::Refused(_) => "refused",
            Self::Sql(_) => "database",
            Self::Expected { .. } => "unexpected_rows",
            Self::Column { .. } => "column",
            Self::TooLarge(_) => "too_large",
            Self::Migration(_) => "migration",
        }
    }
}
