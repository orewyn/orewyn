//! The bytes of `host:database`: what a plugin asks of the database and what it gets back. The SDK
//! encodes a [`Request`] in the guest, and the host decodes it. A [`Reply`] travels the other way
//! ([ADR-0171](../../../../docs/adr/ADR-0171-the-database-is-a-host-service.md)).

mod codec;
mod records;
mod rows;

pub use codec::{Wire, decode, encode};
pub(crate) use records::records;

use alloc::string::String;
use alloc::vec::Vec;

/// A parameter of a statement, or a column of a row.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// SQL `NULL`.
    Null,
    /// A boolean. `SQLite` and `MySQL` store it as 0 or 1 and read it back as [`Value::Int`].
    Bool(bool),
    /// A signed integer of up to 64 bits.
    Int(i64),
    /// A floating-point number.
    Real(f64),
    /// Text.
    Text(String),
    /// Bytes.
    Bytes(Vec<u8>),
}

/// One SQL statement. `?` marks a parameter, and `{{name}}` is the table (or
/// index) `name` with the plugin's prefix and suffix.
#[derive(Debug, Clone, PartialEq)]
pub struct Statement {
    /// The SQL text.
    pub sql: String,
    /// One value for each `?`, in order.
    pub params: Vec<Value>,
    /// The number of rows the statement must change. Any other number rolls the whole batch back.
    pub expect: Option<u64>,
}

/// The SQL of a migration: one text for every database, with overrides for
/// the databases where it differs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sql {
    /// Used where no override is set.
    pub any: String,
    /// The text for `SQLite`.
    pub sqlite: Option<String>,
    /// The text for `MySQL` and `MariaDB`.
    pub mysql: Option<String>,
    /// The text for `PostgreSQL`.
    pub postgres: Option<String>,
}

/// One step of a plugin's schema. Applied once for each database namespace,
/// in version order, and never edited afterwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migration {
    /// The position in the order. It is unique and greater than zero.
    pub version: u32,
    /// What it does, for the history table and error messages.
    pub name: String,
    /// One or more statements.
    pub sql: Sql,
}

/// What a plugin asks of the database.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Statements that run in one transaction: all of them or none.
    Batch(Vec<Statement>),
    /// Every migration of the plugin. The host applies the ones that are new.
    Migrate(Vec<Migration>),
}

/// The result of one statement.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Output {
    /// The column names. The list is empty when the statement returned no rows.
    pub columns: Vec<String>,
    /// The rows, each with one value for each column.
    pub rows: Vec<Vec<Value>>,
    /// The number of rows changed.
    pub affected: u64,
}

/// The answer to a [`Request`]: one [`Output`] for each statement (for
/// [`Request::Migrate`], one whose `affected` counts the migrations applied),
/// or why nothing was done.
pub type Reply = Result<Vec<Output>, String>;

impl Migration {
    /// A migration with one SQL text for every database.
    #[must_use]
    pub fn new(version: u32, name: &str, sql: &str) -> Self {
        Self {
            version,
            name: name.into(),
            sql: Sql {
                any: sql.into(),
                ..Sql::default()
            },
        }
    }
}

impl Statement {
    /// A statement with its parameters.
    #[must_use]
    pub fn new(sql: &str, params: &[Value]) -> Self {
        Self {
            sql: sql.into(),
            params: params.to_vec(),
            expect: None,
        }
    }

    /// Rolls the batch back unless the statement changes `rows` rows.
    #[must_use]
    pub fn expect(mut self, rows: u64) -> Self {
        self.expect = Some(rows);
        self
    }
}
