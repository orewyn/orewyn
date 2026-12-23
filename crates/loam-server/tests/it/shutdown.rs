//! Stopping the binary with a signal.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a failed step fails the test"
)]

use std::net::{SocketAddr, TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// How long the instance gets for each step.
const STEP: Duration = Duration::from_mins(1);

fn wait_for<T>(what: &str, mut ready: impl FnMut() -> Option<T>) -> T {
    let started = Instant::now();
    loop {
        if let Some(value) = ready() {
            return value;
        }
        assert!(started.elapsed() < STEP, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn start(dir: &std::path::Path, port: u16) -> Child {
    let config = dir.join("loam.toml");
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = {port}\nonline-mode = false\ndata-dir = \"{data}\"\n"
    );
    std::fs::write(&config, text).unwrap();
    // A named pipe holds the instance, just after it listens, until it has a reader.
    let pipe = dir.join("metrics");
    assert!(
        Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .unwrap()
            .success()
    );
    Command::new(env!("CARGO_BIN_EXE_loam-server"))
        .current_dir(dir)
        .arg("--config")
        .arg(&config)
        .arg("--metrics-out")
        .arg(&pipe)
        .stdin(Stdio::null())
        .spawn()
        .unwrap()
}

#[test]
fn a_sigterm_right_after_the_port_opens_still_shuts_down_gracefully() {
    let dir = tempfile::tempdir().unwrap();
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut child = start(dir.path(), port);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    wait_for("the port", || TcpStream::connect(addr).ok());
    let pid = child.id().to_string();
    assert!(
        Command::new("kill")
            .args(["-TERM", &pid])
            .status()
            .unwrap()
            .success()
    );
    // Give the signal time to arrive, then let the instance go on.
    std::thread::sleep(Duration::from_millis(200));
    let pipe = dir.path().join("metrics");
    let reader = std::thread::spawn(move || std::fs::read_to_string(pipe));
    let status = wait_for("the exit", || child.try_wait().unwrap());
    assert!(status.success(), "{status}");
    reader.join().unwrap().unwrap();
}
