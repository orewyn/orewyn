//! A second process cannot open a world that another process holds.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::print_stdout,
    reason = "a test file; the child prints to say it holds the lock"
)]

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use orewyn::storage::anvil::SessionLock;

/// Run as a child by the test below: holds the lock until its input closes.
#[test]
fn holder() {
    let Ok(path) = std::env::var("OREWYN_HOLD_LOCK") else {
        return;
    };
    let _lock = SessionLock::acquire(std::path::Path::new(&path)).unwrap();
    println!("held");
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
}

#[test]
fn another_process_holding_the_lock_refuses_us_and_releases_when_it_exits() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.lock");
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([this_test("holder").as_str(), "--exact", "--nocapture"])
        .env("OREWYN_HOLD_LOCK", &path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while !line.contains("held") {
        line.clear();
        assert!(
            out.read_line(&mut line).unwrap() > 0,
            "the holder did not start"
        );
    }
    let err = SessionLock::acquire(&path).unwrap_err().to_string();
    assert!(
        err.contains("session.lock") && err.contains("locked"),
        "{err}"
    );
    drop(child.stdin.take());
    child.wait().unwrap();
    assert!(SessionLock::acquire(&path).is_ok());
}

/// The name the test harness knows a test of this module by.
fn this_test(name: &str) -> String {
    let module = module_path!()
        .split_once("::")
        .map_or("", |(_, module)| module);
    format!("{module}::{name}")
}
