//! The metrics endpoint and RCON, through their network interfaces.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests fail loudly"
)]

use crate::common;

use std::net::{Ipv4Addr, SocketAddr};
use std::process::Stdio;
use std::time::Duration;

use common::plugins;
use common::rcon::{COMMAND, Rcon};
use common::replays::{motd_plugin, traffic};
use orewyn::tools::testclient::{LoginOutcome, TestClient};
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::{TcpSocket, TcpStream};

const RCON: &str = "[rcon]\nenabled = true\nport = 0\npassword = \"hunter2-planted\"\n";

async fn get(addr: SocketAddr, path: &str) -> String {
    let mut s = TcpStream::connect(addr).await.unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n");
    s.write_all(request.as_bytes()).await.unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).await.unwrap();
    out
}

/// Whether `stop` ran and the owner of the instance has not yet seen it.
async fn stopping(instance: &orewyn::instance::Instance) -> bool {
    let stats = instance.kernel_stats();
    tokio::time::timeout(Duration::from_millis(500), stats.stop_requested())
        .await
        .is_ok()
}

/// The value of the first sample line that starts with `name`.
fn sample(text: &str, name: &str) -> f64 {
    text.lines()
        .find_map(|l| l.strip_prefix(name)?.rsplit(' ').next()?.parse().ok())
        .unwrap_or_else(|| panic!("no sample {name} in {text}"))
}

#[tokio::test]
async fn the_endpoint_serves_the_instance_in_prometheus_text() {
    let dir = motd_plugin();
    let instance = plugins::start(&dir, "[metrics]\nenabled = true\nport = 0\n").await;
    let addr = instance.metrics_addr().expect("metrics are on");
    assert!(addr.ip().is_loopback(), "localhost by default");
    traffic(instance.local_addr()).await;
    let mut player = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = player.login("Bo", |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)));
    player.configure(None).await.unwrap();
    player.join().await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;

    let answer = get(addr, "/metrics").await;
    assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
    assert!(answer.contains("# TYPE orewyn_tick_duration_seconds histogram"));
    assert!(sample(&answer, "orewyn_players ") >= 1.0);
    assert!(sample(&answer, "orewyn_entities ") >= 1.0);
    assert!(sample(&answer, "orewyn_ticks_total ") > 1.0);
    assert!(sample(&answer, "orewyn_tick_duration_seconds_count ") > 1.0);
    assert!(
        sample(
            &answer,
            "orewyn_plugin_calls_total{plugin=\"test:fields/motd\"}"
        ) >= 1.0
    );
    // Reading does not reset: the next scrape has at least as many ticks.
    let again = get(addr, "/metrics").await;
    assert!(
        sample(&again, "orewyn_tick_duration_seconds_count ")
            >= sample(&answer, "orewyn_tick_duration_seconds_count ")
    );
    assert!(get(addr, "/").await.starts_with("HTTP/1.1 404"));
    drop(player);
    instance.shutdown().await;
}

/// A connection from another loopback address than the clients of `get`.
async fn from_another_address(addr: SocketAddr) -> TcpStream {
    let socket = TcpSocket::new_v4().unwrap();
    socket
        .bind((Ipv4Addr::new(127, 0, 0, 2), 0).into())
        .unwrap();
    socket.connect(addr).await.unwrap()
}

#[tokio::test]
async fn one_address_has_only_a_share_of_the_metrics_places() {
    const SHARE: usize = 4;
    let instance =
        common::start("online-mode = false\n[metrics]\nenabled = true\nport = 0\n").await;
    let addr = instance.metrics_addr().expect("metrics are on");
    // Silent connections keep their places until the request runs out of time.
    let mut held = Vec::new();
    for _ in 0..SHARE {
        held.push(from_another_address(addr).await);
    }
    let mut over = from_another_address(addr).await;
    let read = tokio::time::timeout(Duration::from_secs(2), over.read(&mut [0; 1])).await;
    assert!(
        matches!(read, Ok(Ok(0) | Err(_))),
        "over the share: {read:?}"
    );
    assert!(
        get(addr, "/metrics")
            .await
            .starts_with("HTTP/1.1 200 OK\r\n")
    );
    drop(held);
    instance.shutdown().await;
}

#[tokio::test]
async fn neither_tool_listens_by_default() {
    let instance = common::start("online-mode = false\n").await;
    assert_eq!(instance.metrics_addr(), None);
    assert_eq!(instance.rcon_addr(), None);
    instance.shutdown().await;
}

#[tokio::test]
async fn rcon_runs_the_commands_after_the_password() {
    let instance = common::start(&format!("online-mode = false\n{RCON}")).await;
    let addr = instance.rcon_addr().expect("RCON is on");
    assert!(addr.ip().is_loopback());

    let mut anonymous = Rcon::connect(addr).await;
    anonymous.send(1, COMMAND, "stop").await.unwrap();
    assert_eq!(
        anonymous.recv().await.unwrap().0,
        -1,
        "no command without a password"
    );
    assert!(anonymous.closed().await);
    assert!(!stopping(&instance).await);

    let mut huge = Rcon::connect(addr).await;
    huge.send(1, 3, &"x".repeat(5000)).await.unwrap();
    assert!(
        huge.closed().await,
        "an oversized packet closes the connection"
    );

    let mut admin = Rcon::connect(addr).await;
    assert!(admin.login("hunter2-planted").await.unwrap());
    assert!(admin.run("help").await.contains("/stop"));
    assert_eq!(
        admin.run("list").await,
        "There are 0 of a max of 20 players online: "
    );
    assert_eq!(
        admin.run("nonsense").await,
        "Unknown or incomplete command: nonsense"
    );

    let mut player = TestClient::connect(instance.local_addr()).await.unwrap();
    player.login("Cleo", |_, _| {}).await.unwrap();
    player.configure(None).await.unwrap();
    player.join().await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        admin.run("/list").await,
        "There are 1 of a max of 20 players online: Cleo"
    );

    assert_eq!(admin.run("stop").await, "Stopping the server");
    assert!(stopping(&instance).await);
    drop(player);
    instance.shutdown().await;
}

#[tokio::test]
async fn five_wrong_passwords_refuse_the_address() {
    let instance = common::start(&format!("online-mode = false\n{RCON}")).await;
    let addr = instance.rcon_addr().unwrap();
    for _ in 0..5 {
        assert!(!Rcon::connect(addr).await.login("guess").await.unwrap());
    }
    // Now even the right password gets no answer.
    let mut locked = Rcon::connect(addr).await;
    assert!(locked.login("hunter2-planted").await.is_err());
    instance.shutdown().await;
}

#[test]
fn rcon_without_a_password_of_8_characters_does_not_start() {
    for password in ["", "password = \"seven77\"\n"] {
        let text = format!("[rcon]\nenabled = true\n{password}");
        let error = orewyn::config::Config::from_toml(&text).unwrap_err();
        assert!(error.to_string().contains("rcon.password"), "{error}");
    }
    let enough = "[rcon]\nenabled = true\npassword = \"eight888\"\n";
    assert!(orewyn::config::Config::from_toml(enough).is_ok());
}

/// The address in the log line with `message`.
async fn address_of(
    log: &mut tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
    message: &str,
) -> SocketAddr {
    loop {
        let line = log.next_line().await.unwrap().expect("the log goes on");
        if line.contains(message) {
            return line.split("addr=").nth(1).unwrap().trim().parse().unwrap();
        }
    }
}

#[tokio::test]
async fn the_binary_stops_over_rcon_and_its_log_hides_the_password() {
    let dir = tempfile::tempdir().unwrap();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let config = dir.path().join("orewyn.toml");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         plugins.dir = {:?}\n[worlds.\"orewyn:world\"]\n{RCON}",
        dir.path().join("plugins"),
    );
    std::fs::write(&config, text).unwrap();
    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_orewyn"))
        .arg("--config")
        .arg(&config)
        .current_dir(dir.path())
        .env("NO_COLOR", "1")
        .env("RUST_LOG", "info")
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut log = BufReader::new(child.stdout.take().unwrap()).lines();
    let addr = tokio::time::timeout(
        Duration::from_mins(1),
        address_of(&mut log, "RCON listening"),
    )
    .await
    .unwrap();
    let mut admin = Rcon::connect(addr).await;
    assert!(admin.login("hunter2-planted").await.unwrap());
    // The command name is logged, so this puts the password in a log line.
    admin.run("hunter2-planted").await;
    admin.run("stop").await;
    let status = tokio::time::timeout(Duration::from_secs(30), child.wait())
        .await
        .expect("the instance stops")
        .unwrap();
    assert!(status.success(), "{status}");
    let mut rest = String::new();
    while let Some(line) = log.next_line().await.unwrap() {
        rest.push_str(&line);
        rest.push('\n');
    }
    assert!(
        rest.contains("command=\"<redacted>\"") || rest.contains("command=<redacted>"),
        "{rest}"
    );
    assert!(!rest.contains("hunter2"), "{rest}");
}
