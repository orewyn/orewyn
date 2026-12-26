//! A database on another machine without a verifying TLS mode is warned
//! about (CWE-295).

#![allow(clippy::unwrap_used, reason = "tests")]

use orewyn::plugin::host::db::{Database, Limits};
use tokio::runtime::Handle;

use crate::common::logs;

const WARNING: &str = "the database connection does not verify the server";

fn warns(url: &str, host: &str) -> bool {
    let from = logs::lines().len();
    Database::new(url.to_owned(), Limits::default(), Handle::current()).unwrap();
    logs::has_line_since(from, &[WARNING, host])
}

#[tokio::test]
async fn a_remote_database_without_verified_tls_is_warned_about() {
    logs::capture();
    for url in [
        "postgres://u:secret@pg.example/orewyn",
        "postgres://u:secret@pg.example/orewyn?sslmode=require",
        "postgresql://u:secret@localhost/orewyn?host=pg.example",
        "mysql://u:secret@my.example/orewyn",
        "mariadb://u:secret@my.example/orewyn?ssl-mode=REQUIRED",
    ] {
        assert!(warns(url, ".example"), "{url}");
    }
    for url in [
        "postgres://u:secret@pg.example/orewyn?sslmode=verify-full",
        "postgres://u:secret@pg.example/orewyn?sslmode=verify-ca",
        "mysql://u:secret@my.example/orewyn?ssl-mode=VERIFY_IDENTITY",
        "mariadb://u:secret@my.example/orewyn?ssl-mode=VERIFY_CA",
        "postgres://u:secret@localhost/orewyn",
        "postgres://u:secret@127.0.0.1/orewyn",
        "mysql://u:secret@[::1]/orewyn",
        "postgres://u:secret@%2Fvar%2Frun%2Fpostgresql/orewyn",
        "sqlite:orewyn.db",
    ] {
        assert!(!warns(url, ""), "{url}");
    }
    assert!(!logs::has_line(&["secret"]));
}
