//! The arenas of glibc that the binary starts with.
#![cfg(all(target_os = "linux", target_env = "gnu"))]
#![allow(clippy::unwrap_used, reason = "a failed step fails the test")]

use std::net::{SocketAddr, TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// What `MALLOC_ARENA_MAX` is in an instance started with it set to `operators`.
fn arenas(operators: Option<&str>) -> String {
    let dir = tempfile::tempdir().unwrap();
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = {port}\nonline-mode = false\ndata-dir = \"{data}\"\n"
    );
    std::fs::write(dir.path().join("orewyn.toml"), text).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_orewyn"));
    command
        .current_dir(dir.path())
        .args(["--config", "orewyn.toml"])
        .env_remove("MALLOC_ARENA_MAX")
        .env_remove("GLIBC_TUNABLES")
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    if let Some(value) = operators {
        command.env("MALLOC_ARENA_MAX", value);
    }
    let mut child = command.spawn().unwrap();
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let started = Instant::now();
    while TcpStream::connect(addr).is_err() {
        assert!(started.elapsed() < Duration::from_mins(1), "no port");
        std::thread::sleep(Duration::from_millis(20));
    }
    let environ = std::fs::read_to_string(format!("/proc/{}/environ", child.id())).unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    environ
        .split('\0')
        .find_map(|entry| entry.strip_prefix("MALLOC_ARENA_MAX="))
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn the_instance_caps_the_arenas_unless_the_operator_set_them() {
    let cores = std::thread::available_parallelism().unwrap().get();
    assert_eq!(arenas(None), (cores / 2).max(2).to_string());
    assert_eq!(arenas(Some("7")), "7");
}
