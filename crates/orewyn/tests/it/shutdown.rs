//! Stopping the binary with a signal.
#![cfg(unix)]

use crate::common::clock;
use crate::common::ports::reserved;
use std::net::{SocketAddr, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

/// How long the instance gets for each step.
const STEP: Duration = Duration::from_mins(1);

fn wait_for<T>(what: &str, mut ready: impl FnMut() -> Option<T>) -> T {
    let started = clock::now();
    loop {
        if let Some(value) = ready() {
            return value;
        }
        assert!(clock::since(started) < STEP, "timed out waiting for {what}");
        clock::blocking::sleep(Duration::from_millis(20));
    }
}

fn start(dir: &std::path::Path, port: u16) -> Child {
    let config = dir.join("orewyn.toml");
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
    Command::new(env!("CARGO_BIN_EXE_orewyn"))
        .current_dir(dir)
        .arg("--config")
        .arg(&config)
        .arg("--metrics-out")
        .arg(&pipe)
        .stdin(Stdio::null())
        .spawn()
        .unwrap()
}

/// Whether a `SIGTERM` to the process is still on its way, which only Linux tells.
fn term_pending(pid: u32) -> bool {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    let mask = status.lines().find_map(|l| l.strip_prefix("ShdPnd:"));
    let mask = mask.and_then(|m| u64::from_str_radix(m.trim(), 16).ok());
    mask.is_some_and(|m| m & (1 << 14) != 0)
}

#[test]
fn a_sigterm_right_after_the_port_opens_still_shuts_down_gracefully() {
    let dir = tempfile::tempdir().unwrap();
    let port = reserved().port();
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
    // Let the instance go on only once the signal has arrived.
    wait_for("the signal", || (!term_pending(child.id())).then_some(()));
    let pipe = dir.path().join("metrics");
    let reader = std::thread::spawn(move || std::fs::read_to_string(pipe));
    let status = wait_for("the exit", || child.try_wait().unwrap());
    assert!(status.success(), "{status}");
    reader.join().unwrap().unwrap();
}
