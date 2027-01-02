//! The messages that the binary sends systemd over the socket it names.
#![cfg(unix)]

use std::os::unix::net::UnixDatagram;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::common::clock;
use crate::common::ports::reserved;

/// How long the instance gets for each step.
const STEP: Duration = Duration::from_mins(1);

/// The instance, which ends with the test.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Reads messages until one has the line `wanted`, and gives them all.
fn until(socket: &UnixDatagram, wanted: &str) -> Vec<String> {
    let started = clock::now();
    let mut heard = Vec::new();
    let mut buffer = [0; 512];
    loop {
        if let Ok(n) = socket.recv(&mut buffer) {
            let message = String::from_utf8_lossy(&buffer[..n]).into_owned();
            let found = message.lines().any(|line| line == wanted);
            heard.push(message);
            if found {
                return heard;
            }
        }
        assert!(clock::since(started) < STEP, "no {wanted}, only {heard:?}");
    }
}

#[test]
fn systemd_hears_ready_the_watchdog_and_the_stop() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notify");
    let socket = UnixDatagram::bind(&path).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    let config = dir.path().join("orewyn.toml");
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let port = reserved().port();
    let text = format!(
        "bind = \"127.0.0.1\"\nport = {port}\nonline-mode = false\ndata-dir = \"{data}\"\n"
    );
    std::fs::write(&config, text).unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_orewyn"))
        .current_dir(dir.path())
        .arg("--config")
        .arg(&config)
        .env("NOTIFY_SOCKET", &path)
        .env("WATCHDOG_USEC", "200000")
        .env_remove("WATCHDOG_PID")
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    let mut running = Running(child);

    let start = until(&socket, "READY=1");
    assert!(
        start.iter().any(|m| m.lines().any(|l| l == "STATUS=ready")),
        "{start:?}"
    );
    until(&socket, "WATCHDOG=1");
    let pid = running.0.id().to_string();
    let kill = Command::new("kill").args(["-TERM", &pid]).status();
    assert!(kill.unwrap().success());
    let stop = until(&socket, "STOPPING=1");
    let last = stop.last().unwrap();
    assert!(last.contains("EXTEND_TIMEOUT_USEC="), "{last}");
    let status = running.0.wait().unwrap();
    assert!(status.success(), "{status}");
}
