use orewyn_shared::world::db::{Output, Statement, Value};
use std::sync::Arc;

use sqlx::encode::{Encode, IsNull};
use sqlx::error::BoxDynError;
use sqlx::postgres::types::Oid;
use sqlx::postgres::{PgArgumentBuffer, PgArguments, PgConnectOptions, PgPoolOptions, PgSslMode};
use sqlx::postgres::{PgRow, PgTypeInfo};
use sqlx::query::Query;
use sqlx::{AssertSqlSafe, PgPool, Postgres, Row as _, Type, TypeInfo as _, ValueRef as _};

use super::relay::{self, Relay};
use super::run_batch;
use orewyn_model::clock::Clock;

use crate::error::Error;
use crate::limits::Limits;
use crate::namespace::Namespace;
use crate::url::Kind;

/// Connects, and for a schema creates it and makes it the search path.
pub(super) async fn open(
    url: &str,
    schema: Option<&str>,
    limits: &Limits,
    clock: &Arc<dyn Clock>,
) -> Result<(PgPool, Option<Relay>), Error> {
    let (options, relay) = relay::postgres(url.parse()?, limits.timeout, clock)?;
    match connect(options, schema, limits).await {
        Ok(pool) => Ok((pool, relay)),
        Err(error) => Err(match relay {
            Some(relay) => relay.explain(error),
            None => error,
        }),
    }
}

async fn connect(
    mut options: PgConnectOptions,
    schema: Option<&str>,
    limits: &Limits,
) -> Result<PgPool, Error> {
    let pools = PgPoolOptions::new()
        .max_connections(limits.connections)
        .acquire_timeout(limits.timeout);
    if let Some(schema) = schema {
        let first = pools.clone().connect_with(options.clone()).await?;
        let sql = format!("CREATE SCHEMA IF NOT EXISTS \"{schema}\"");
        // Two instances that create one schema at the same moment can collide
        // despite `IF NOT EXISTS`; the second try sees the schema.
        if sqlx::raw_sql(AssertSqlSafe(sql.clone()))
            .execute(&first)
            .await
            .is_err()
        {
            sqlx::raw_sql(AssertSqlSafe(sql)).execute(&first).await?;
        }
        first.close().await;
        options = options.options([("search_path", format!("\"{schema}\""))]);
    }
    Ok(pools.connect_with(options).await?)
}

/// The host that `url` reaches over TCP without checking who answers.
pub(super) fn unverified_host(url: &str) -> Option<String> {
    let options: PgConnectOptions = url.parse().ok()?;
    let verified = matches!(
        options.get_ssl_mode(),
        PgSslMode::VerifyCa | PgSslMode::VerifyFull
    );
    // ponytail: `hostaddr` has no getter in sqlx, so the host name stands for
    // it; read the URL's `hostaddr` too if admins come to use it.
    (!verified && options.get_socket().is_none()).then(|| options.get_host().to_owned())
}

/// A `NULL` with no type, so the server takes the type of the column. A typed
/// `NULL` would be refused for a column of another type.
struct Null;

impl Type<Postgres> for Null {
    fn type_info() -> PgTypeInfo {
        PgTypeInfo::with_oid(Oid(0))
    }
}

impl Encode<'_, Postgres> for Null {
    fn encode_by_ref(&self, _: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        Ok(IsNull::Yes)
    }
}

type Bound<'q> = Query<'q, Postgres, PgArguments>;

fn bind(query: Bound<'_>, value: Value) -> Bound<'_> {
    match value {
        Value::Null => query.bind(Null),
        Value::Bool(v) => query.bind(v),
        Value::Int(v) => query.bind(v),
        Value::Real(v) => query.bind(v),
        Value::Text(v) => query.bind(v),
        Value::Bytes(v) => query.bind(v),
    }
}

/// The length of a text or bytes, read without a copy; 0 for other values.
fn size(row: &PgRow, i: usize) -> Result<usize, Error> {
    let raw = row.try_get_raw(i)?;
    if raw.is_null() {
        return Ok(0);
    }
    Ok(match raw.type_info().name() {
        "TEXT" | "VARCHAR" | "CHAR" | "NAME" | "BYTEA" => {
            row.try_get_unchecked::<&[u8], _>(i)?.len()
        }
        _ => 0,
    })
}

fn value(row: &PgRow, i: usize) -> Result<Value, Error> {
    let raw = row.try_get_raw(i)?;
    if raw.is_null() {
        return Ok(Value::Null);
    }
    let info = raw.type_info();
    Ok(match info.name() {
        "BOOL" => Value::Bool(row.try_get(i)?),
        "INT2" => Value::Int(row.try_get::<i16, _>(i)?.into()),
        "INT4" => Value::Int(row.try_get::<i32, _>(i)?.into()),
        "INT8" => Value::Int(row.try_get(i)?),
        "FLOAT4" => Value::Real(row.try_get::<f32, _>(i)?.into()),
        "FLOAT8" => Value::Real(row.try_get(i)?),
        "TEXT" | "VARCHAR" | "CHAR" | "NAME" => Value::Text(row.try_get_unchecked(i)?),
        "BYTEA" => Value::Bytes(row.try_get(i)?),
        "VOID" => Value::Null,
        kind => {
            use sqlx::Column as _;
            let column = row.columns().get(i).map_or("?", |c| c.name()).to_owned();
            let kind = kind.to_owned();
            return Err(Error::Column { column, kind });
        }
    })
}

pub(super) async fn batch(
    pool: &PgPool,
    ns: &Namespace,
    statements: Vec<Statement>,
    limits: &Limits,
) -> Result<Vec<Output>, Error> {
    // Not persistent: the driver caches a prepared statement by its text, with
    // the parameter types of the first run, and a plugin's next run of the
    // same text may bind other types.
    run_batch!(
        pool,
        ns,
        statements,
        limits,
        Kind::Postgres,
        false,
        async {
            let mut tx = pool.begin().await?;
            // The server goes on with a statement that the host gave up on.
            let ms = limits.timeout.as_millis();
            let sql = format!("SET LOCAL statement_timeout = {ms}");
            sqlx::raw_sql(AssertSqlSafe(sql)).execute(&mut *tx).await?;
            Ok::<_, Error>(tx)
        },
        bind,
        size,
        value
    )
}
