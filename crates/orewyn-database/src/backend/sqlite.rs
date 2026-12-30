use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use orewyn_model::clock::{Clock, sleep};
use orewyn_shared::world::db::{Output, Statement, Value};
use sqlx::query::Query;
use sqlx::sqlite::{SqliteArguments, SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::sqlite::{SqliteRow, SqliteSynchronous};
use sqlx::{Row as _, Sqlite, SqliteConnection, SqlitePool, TypeInfo as _, ValueRef as _};

use super::run_batch;
use crate::error::Error;
use crate::limits::Limits;
use crate::namespace::Namespace;
use crate::url::Kind;

const RETRY: Duration = Duration::from_millis(20);

/// Opens the file of the URL, or for a schema the file `<schema>.db` beside it.
pub(super) async fn open(
    url: &str,
    schema: Option<&str>,
    limits: &Limits,
    clock: &dyn Clock,
) -> Result<SqlitePool, Error> {
    let mut options: SqliteConnectOptions = url.parse()?;
    if let Some(schema) = schema {
        let file = options.get_filename();
        let dir = file.parent().unwrap_or_else(|| Path::new("."));
        options = options.clone().filename(dir.join(format!("{schema}.db")));
    }
    let options = options
        .create_if_missing(true)
        // Several instances of one machine share the file: readers do not
        // block the writer, and a writer waits for the other.
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(limits.timeout)
        // Rows wait here before the budget sees them.
        .row_buffer_size(1);
    let pools = SqlitePoolOptions::new()
        .max_connections(limits.connections)
        .acquire_timeout(limits.timeout);
    // Turning a new file to WAL takes a lock that `busy_timeout` does not wait
    // for, so instances that start together try again.
    let deadline = clock.now() + limits.timeout;
    loop {
        match pools.clone().connect_with(options.clone()).await {
            Ok(pool) => return Ok(pool),
            Err(e) if busy(&e) && clock.now() < deadline => sleep(RETRY).await,
            Err(e) => return Err(e.into()),
        }
    }
}

/// `SQLITE_BUSY`, whatever its extended code.
fn busy(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(sqlx::error::DatabaseError::code)
        .and_then(|code| code.parse::<u32>().ok())
        .is_some_and(|code| code & 0xff == 5)
}

/// Interrupts whatever runs on `conn` after `time`. Dropping a future does not
/// stop `SQLite`, so a statement that returns no row would keep its connection.
/// Every user of a connection of the pool sets its own.
pub(crate) async fn deadline(
    conn: &mut SqliteConnection,
    time: Duration,
    clock: Arc<dyn Clock>,
) -> Result<(), Error> {
    let end = clock.now() + time;
    let mut handle = conn.lock_handle().await?;
    handle.set_progress_handler(1000, move || clock.now() < end);
    Ok(())
}

type Bound<'q> = Query<'q, Sqlite, SqliteArguments>;

// twin: the queries of the two databases share no trait that binds a value
fn bind(query: Bound<'_>, value: Value) -> Bound<'_> {
    match value {
        Value::Null => query.bind(None::<i64>),
        Value::Bool(v) => query.bind(v),
        Value::Int(v) => query.bind(v),
        Value::Real(v) => query.bind(v),
        Value::Text(v) => query.bind(v),
        Value::Bytes(v) => query.bind(v),
    }
}

/// The length of a text or bytes, read without a copy; 0 for other values.
fn size(row: &SqliteRow, i: usize) -> Result<usize, Error> {
    let raw = row.try_get_raw(i)?;
    if raw.is_null() {
        return Ok(0);
    }
    Ok(match raw.type_info().name() {
        "TEXT" => row.try_get_unchecked::<&str, _>(i)?.len(),
        "BLOB" => row.try_get_unchecked::<&[u8], _>(i)?.len(),
        _ => 0,
    })
}

/// `SQLite` types each value, not each column.
fn value(row: &SqliteRow, i: usize) -> Result<Value, Error> {
    let raw = row.try_get_raw(i)?;
    if raw.is_null() {
        return Ok(Value::Null);
    }
    let info = raw.type_info();
    Ok(match info.name() {
        "TEXT" => Value::Text(row.try_get_unchecked(i)?),
        "BLOB" => Value::Bytes(row.try_get_unchecked(i)?),
        "REAL" => Value::Real(row.try_get_unchecked(i)?),
        _ => Value::Int(row.try_get_unchecked(i)?),
    })
}

pub(super) async fn batch(
    pool: &SqlitePool,
    ns: &Namespace,
    statements: Vec<Statement>,
    limits: &Limits,
    clock: &Arc<dyn Clock>,
) -> Result<Vec<Output>, Error> {
    // A batch takes the write lock at its start: a transaction that reads and
    // then writes cannot wait for another writer and would fail instead.
    let begin = if statements.len() > 1 {
        "BEGIN IMMEDIATE"
    } else {
        "BEGIN"
    };
    run_batch!(
        pool,
        ns,
        statements,
        limits,
        Kind::Sqlite,
        true,
        async {
            let mut tx = pool.begin_with(begin).await?;
            deadline(&mut tx, limits.timeout, Arc::clone(clock)).await?;
            Ok::<_, Error>(tx)
        },
        bind,
        size,
        value
    )
}
