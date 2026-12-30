use orewyn_shared::world::db::{Output, Statement, Value};
use std::sync::Arc;

use sqlx::mysql::{MySqlArguments, MySqlConnectOptions, MySqlPoolOptions, MySqlRow, MySqlSslMode};
use sqlx::query::Query;
use sqlx::{AssertSqlSafe, MySql, MySqlPool, Row as _, TypeInfo as _, ValueRef as _};

use super::relay::{self, Relay};
use super::{Abandon, run_batch};
use orewyn_model::clock::Clock;

use crate::error::Error;
use crate::limits::Limits;
use crate::namespace::Namespace;
use crate::url::Kind;

/// Connects to the database of the URL, or creates and uses the database `schema`.
pub(super) async fn open(
    url: &str,
    schema: Option<&str>,
    limits: &Limits,
    clock: &Arc<dyn Clock>,
) -> Result<(MySqlPool, Option<Relay>), Error> {
    let (options, relay) = relay::mysql(options(url)?, limits.timeout, clock)?;
    match connect(options, schema, limits).await {
        Ok(pool) => Ok((pool, relay)),
        Err(error) => Err(match relay {
            Some(relay) => relay.explain(error),
            None => error,
        }),
    }
}

async fn connect(
    mut options: MySqlConnectOptions,
    schema: Option<&str>,
    limits: &Limits,
) -> Result<MySqlPool, Error> {
    let pools = MySqlPoolOptions::new()
        .max_connections(limits.connections)
        .acquire_timeout(limits.timeout);
    if let Some(schema) = schema {
        let first = pools.clone().connect_with(options.clone()).await?;
        let sql = format!("CREATE DATABASE IF NOT EXISTS `{schema}`");
        sqlx::raw_sql(AssertSqlSafe(sql)).execute(&first).await?;
        first.close().await;
        options = options.database(schema);
    }
    Ok(pools.connect_with(options).await?)
}

fn options(url: &str) -> Result<MySqlConnectOptions, sqlx::Error> {
    // The driver knows one scheme; MariaDB speaks the same protocol.
    url.replacen("mariadb:", "mysql:", 1).parse()
}

/// The host that `url` reaches over TCP without checking who answers.
pub(super) fn unverified_host(url: &str) -> Option<String> {
    let options = options(url).ok()?;
    let verified = matches!(
        options.get_ssl_mode(),
        MySqlSslMode::VerifyCa | MySqlSslMode::VerifyIdentity
    );
    (!verified && options.get_socket().is_none()).then(|| options.get_host().to_owned())
}

type Bound<'q> = Query<'q, MySql, MySqlArguments>;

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
fn size(row: &MySqlRow, i: usize) -> Result<usize, Error> {
    let raw = row.try_get_raw(i)?;
    if raw.is_null() {
        return Ok(0);
    }
    Ok(match raw.type_info().name() {
        "CHAR" | "VARCHAR" | "TINYTEXT" | "TEXT" | "MEDIUMTEXT" | "LONGTEXT" | "ENUM"
        | "BINARY" | "VARBINARY" | "TINYBLOB" | "BLOB" | "MEDIUMBLOB" | "LONGBLOB" => {
            row.try_get_unchecked::<&[u8], _>(i)?.len()
        }
        _ => 0,
    })
}

fn value(row: &MySqlRow, i: usize) -> Result<Value, Error> {
    let raw = row.try_get_raw(i)?;
    if raw.is_null() {
        return Ok(Value::Null);
    }
    let info = raw.type_info();
    let kind = info.name();
    Ok(match kind {
        "BOOLEAN" | "TINYINT" | "SMALLINT" | "MEDIUMINT" | "INT" | "BIGINT" => {
            Value::Int(row.try_get_unchecked(i)?)
        }
        k if k.ends_with(" UNSIGNED") => {
            let v: u64 = row.try_get_unchecked(i)?;
            Value::Int(i64::try_from(v).map_err(|_| column(row, i, kind))?)
        }
        "FLOAT" => Value::Real(f64::from(row.try_get_unchecked::<f32, _>(i)?)),
        "DOUBLE" => Value::Real(row.try_get_unchecked(i)?),
        "CHAR" | "VARCHAR" | "TINYTEXT" | "TEXT" | "MEDIUMTEXT" | "LONGTEXT" | "ENUM" => {
            Value::Text(row.try_get_unchecked(i)?)
        }
        "BINARY" | "VARBINARY" | "TINYBLOB" | "BLOB" | "MEDIUMBLOB" | "LONGBLOB" => {
            Value::Bytes(row.try_get_unchecked(i)?)
        }
        _ => return Err(column(row, i, kind)),
    })
}

fn column(row: &MySqlRow, i: usize, kind: &str) -> Error {
    use sqlx::Column as _;
    let column = row.columns().get(i).map_or("?", |c| c.name()).to_owned();
    Error::Column {
        column,
        kind: kind.to_owned(),
    }
}

pub(super) async fn batch(
    pool: &MySqlPool,
    ns: &Namespace,
    statements: Vec<Statement>,
    limits: &Limits,
) -> Result<Vec<Output>, Error> {
    let mut abandon = None;
    let done = async {
        run_batch!(
            pool,
            ns,
            statements,
            limits,
            Kind::MySql,
            true,
            async {
                let mut tx = pool.begin().await?;
                let options = pool.connect_options();
                abandon = Some(Abandon::watch(&mut tx, options, limits.timeout).await?);
                Ok::<_, Error>(tx)
            },
            bind,
            size,
            value
        )
    }
    .await;
    if let Some(abandon) = abandon {
        abandon.disarm();
    }
    done
}
