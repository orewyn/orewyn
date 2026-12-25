//! A plugin's SQL cannot reach a file other than its database (CWE-73).

#![allow(clippy::unwrap_used, reason = "tests")]

use orewyn::plugin::host::db::{Database, Limits, Migration, Namespace, Queue, Request, Sql};
use tokio::runtime::Handle;

use super::databases::{ask, statement};

/// `{dir}` stands for the folder of the database. Each names a file that does
/// not exist, or changes one.
const REFUSED: &[&str] = &[
    "ATTACH DATABASE '{dir}/attached.db' AS x",
    "attach '{dir}/lower.db' as x",
    "SELECT 1; ATTACH '{dir}/second.db' AS x",
    "/* a */ EXPLAIN ATTACH '{dir}/explained.db' AS x",
    "SELECT [a'] FROM (SELECT 1 AS [a']); ATTACH '{dir}/bracket.db' AS x",
    "SELECT $a('); ATTACH '{dir}/variable.db' AS x; --')",
    "SELECT $$; ATTACH '{dir}/dollars.db' AS x; --$$",
    "\u{feff}ATTACH '{dir}/marked.db' AS x",
    "\u{a0}ATTACH '{dir}/trimmed.db' AS x",
    "\u{3000}VACUUM INTO '{dir}/wide.db'",
    "DETACH x",
    "VACUUM INTO '{dir}/copy.db'",
    "VACUUM",
    "PRAGMA journal_mode = DELETE",
    "PRAGMA user_version = 7",
    "SELECT load_extension('{dir}/library')",
];

fn files(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        // SQLite's own log beside the database comes and goes.
        .filter(|name| !name.starts_with("test.db-"))
        .collect();
    names.sort();
    names
}

fn migration(sql: String) -> Request {
    Request::Migrate(vec![Migration {
        version: 1,
        name: "reach".to_owned(),
        sql: Sql {
            any: sql,
            ..Sql::default()
        },
    }])
}

#[tokio::test(flavor = "multi_thread")]
async fn sqlite_statements_stay_inside_the_database() {
    let dir = std::env::temp_dir().join(format!("orewyn-db-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let url = format!("sqlite:{}", dir.join("test.db").display());
    let database = Database::new(url, Limits::default(), Handle::current()).unwrap();
    let queue = |name: &str| -> Queue { database.queue(name.to_owned(), Namespace::default()) };
    let plugin = queue("t:files");
    let select = Request::Batch(vec![statement("SELECT 'PRAGMA' AS \"vacuum\"", vec![])]);
    ask(&plugin, select.clone()).await.unwrap();
    let before = files(&dir);

    for (index, sql) in REFUSED.iter().enumerate() {
        let sql = sql.replace("{dir}", dir.to_str().unwrap());
        let batch = Request::Batch(vec![statement(&sql, vec![])]);
        let reply = ask(&plugin, batch).await;
        assert!(reply.is_err(), "{sql}: {reply:?}");
        // A failed migration stops its queue, so each has a queue of its own.
        let reply = ask(&queue(&format!("t:m{index}")), migration(sql.clone())).await;
        assert!(reply.is_err(), "migration {sql}: {reply:?}");
        assert_eq!(files(&dir), before, "{sql}");
    }
    ask(&plugin, select).await.unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}
