//! What a plugin observes, on every database. `SQLite` always runs. `MySQL` (or
//! `MariaDB`) and `PostgreSQL` run when `OREWYN_TEST_MYSQL` and
//! `OREWYN_TEST_POSTGRES` hold the URL of an empty database.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

use std::sync::Arc;

use orewyn::plugin::host::db::{
    Database, Limits, Migration, Namespace, Queue, Reply, Request, Sql, Statement, Value,
};
use tokio::runtime::Handle;
use tokio::sync::oneshot;

pub(super) async fn ask(queue: &Queue, request: Request) -> Reply {
    let (tx, rx) = oneshot::channel();
    queue
        .submit(request, move |reply| drop(tx.send(reply)))
        .unwrap();
    rx.await.unwrap()
}

pub(super) fn statement(sql: &str, params: Vec<Value>) -> Statement {
    Statement {
        sql: sql.to_owned(),
        params,
        expect: None,
    }
}

fn migrations() -> Request {
    let step = |version, sql: &str| Migration {
        version,
        name: format!("step {version}"),
        sql: Sql {
            any: sql.to_owned(),
            ..Sql::default()
        },
    };
    Request::Migrate(vec![
        step(
            1,
            "CREATE TABLE {{wallets}} (name VARCHAR(64) PRIMARY KEY, coins BIGINT NOT NULL); \
             CREATE INDEX {{wallets_coins}} ON {{wallets}} (coins)",
        ),
        step(2, "ALTER TABLE {{wallets}} ADD COLUMN note VARCHAR(64)"),
    ])
}

fn text(t: &str) -> Value {
    Value::Text(t.to_owned())
}

/// Moves coins from `ann` to `bob`, or does nothing.
fn pay(coins: i64) -> Request {
    let mut take = statement(
        "UPDATE {{wallets}} SET coins = coins - ? WHERE name = ? AND coins >= ?",
        vec![Value::Int(coins), text("ann"), Value::Int(coins)],
    );
    take.expect = Some(1);
    let give = statement(
        "UPDATE {{wallets}} SET coins = coins + ? WHERE name = ?",
        vec![Value::Int(coins), text("bob")],
    );
    Request::Batch(vec![take, give])
}

fn balances() -> Request {
    Request::Batch(vec![statement(
        "SELECT name, coins, note FROM {{wallets}} ORDER BY name",
        vec![],
    )])
}

async fn scenario(url: &str, ns: Namespace) {
    let open = || Database::new(url.to_owned(), Limits::default(), Handle::current()).unwrap();
    let (first, second): (Arc<Database>, _) = (open(), open());
    let one = first.queue("t:economy".to_owned(), ns.clone());
    let two = second.queue("t:economy".to_owned(), ns.clone());

    // Two instances start at once; each migration runs once.
    let (left, right) = tokio::join!(ask(&one, migrations()), ask(&two, migrations()));
    assert_eq!(
        left.unwrap()[0].affected + right.unwrap()[0].affected,
        2,
        "{url}"
    );

    let insert = "INSERT INTO {{wallets}} (name, coins, note) VALUES (?, ?, ?)";
    ask(
        &one,
        Request::Batch(vec![
            statement(insert, vec![text("ann"), Value::Int(10), Value::Null]),
            statement(insert, vec![text("bob"), Value::Int(0), text("new")]),
        ]),
    )
    .await
    .unwrap();
    ask(&two, pay(7)).await.unwrap();
    let refused = ask(&one, pay(7)).await.unwrap_err();
    assert!(refused.contains("rolled back"), "{url}: {refused}");

    let rows = ask(&two, balances()).await.unwrap().remove(0);
    assert_eq!(rows.columns, ["name", "coins", "note"], "{url}");
    assert_eq!(
        rows.rows,
        [
            vec![text("ann"), Value::Int(3), Value::Null],
            vec![text("bob"), Value::Int(7), text("new")],
        ],
        "{url}"
    );

    // An edited migration is refused, and the queue answers with why.
    let again = first.queue("t:economy".to_owned(), ns);
    let Request::Migrate(mut edited) = migrations() else {
        panic!("not a migration")
    };
    edited[0].sql.any.push_str(" -- edited");
    let why = ask(&again, Request::Migrate(edited)).await.unwrap_err();
    assert!(why.contains("changed after"), "{url}: {why}");
    assert_eq!(ask(&again, balances()).await.unwrap_err(), why, "{url}");
}

async fn every_namespace(url: &str) {
    scenario(url, Namespace::new("t_eco_", "_v", None).unwrap()).await;
    scenario(
        url,
        Namespace::new("", "", Some("orewyn_own_schema")).unwrap(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sqlite() {
    let dir = std::env::temp_dir().join(format!("orewyn-db-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    every_namespace(&format!("sqlite:{}", dir.join("test.db").display())).await;
    assert!(dir.join("orewyn_own_schema.db").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn mysql() {
    if let Ok(url) = std::env::var("OREWYN_TEST_MYSQL") {
        every_namespace(&url).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn postgres() {
    if let Ok(url) = std::env::var("OREWYN_TEST_POSTGRES") {
        every_namespace(&url).await;
    }
}

/// Instances of one machine that create the `SQLite` file at the same moment
/// wait for each other.
#[tokio::test(flavor = "multi_thread")]
async fn sqlite_instances_can_start_together_on_a_new_file() {
    let dir = std::env::temp_dir().join(format!("orewyn-db-race-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for round in 0..50 {
        let url = format!("sqlite:{}", dir.join(format!("{round}.db")).display());
        let instances: Vec<_> = (0..4)
            .map(|_| Database::new(url.clone(), Limits::default(), Handle::current()).unwrap())
            .map(|db| db.queue("t:economy".to_owned(), Namespace::default()))
            .collect();
        let replies =
            futures_util::future::join_all(instances.iter().map(|queue| ask(queue, migrations())))
                .await;
        for reply in replies {
            reply.unwrap();
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}
