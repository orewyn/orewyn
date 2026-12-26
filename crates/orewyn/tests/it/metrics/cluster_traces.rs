//! The trace of a login through a proxy. Traces belong to the process, so each
//! instance of the cluster is a run of the binary.

use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use orewyn::net::link::{Role, certs};
use orewyn::tools::testclient::TestClient;
use tokio::process::{Child, Command};

use super::collector::Collector;
use crate::common::plugins::{config_text, stage};

const WAIT: Duration = Duration::from_mins(1);

fn free_address() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap()
}

fn start(dir: &Path, name: &str, toml: &str) -> Child {
    let config = dir.join(format!("{name}.toml"));
    std::fs::write(&config, toml).unwrap();
    Command::new(env!("CARGO_BIN_EXE_orewyn"))
        .arg("--config")
        .arg(&config)
        .current_dir(dir)
        .env_remove("RUST_LOG")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap()
}

/// Stops an instance, which pushes what it still holds.
async fn stop(mut child: Child) {
    let pid = child.id().expect("it still runs").to_string();
    // Only the console of a game instance takes `stop`; every mode takes the signal.
    let sent = Command::new("kill").args(["-TERM", &pid]).status().await;
    assert!(sent.unwrap().success());
    let status = tokio::time::timeout(WAIT, child.wait()).await;
    assert!(status.expect("the instance stops").unwrap().success());
}

/// Joins once the cluster is linked and takes identities.
async fn join(proxy: SocketAddr) -> TestClient {
    let started = Instant::now();
    loop {
        if let Ok(mut client) = TestClient::connect(proxy).await
            && client.join_offline("Ann").await.is_ok()
        {
            return client;
        }
        assert!(started.elapsed() < WAIT, "nobody can join");
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

// Windows has no signal to send to another process.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_login_through_a_proxy_is_one_trace_across_the_cluster() {
    let dir = tempfile::tempdir().unwrap();
    let certificates = dir.path().join("certs");
    certs::create_ca(&certificates).unwrap();
    for (name, role) in [
        ("service-1", Role::Service),
        ("game-1", Role::Game),
        ("proxy-1", Role::Proxy),
    ] {
        certs::issue(&certificates, &name.parse().unwrap(), role, 1).unwrap();
    }
    let (collector, addr) = Collector::start("http").await;
    let otlp = format!("[otlp]\nendpoint = \"http://{addr}\"\ntraces = true\n");
    let certificates = certificates.display();
    let cluster =
        |name: &str| format!("[cluster]\nname = \"{name}\"\ncertificates = '{certificates}'\n");
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let (service_at, game_at, proxy_at) = (free_address(), free_address(), free_address());

    let service = format!(
        "mode = \"service\"\ndata-dir = {data:?}\n{}listen = \"{service_at}\"\n{otlp}",
        cluster("service-1")
    );
    let service = start(dir.path(), "service-1", &service);
    let game = format!(
        "mode = \"game\"\nuser-cache-file = \"usercache.json\"\n{}listen = \"{game_at}\"\n\
         outbox = \"outbox.db\"\nservice.service-1 = \"{service_at}\"\n{otlp}",
        cluster("game-1")
    );
    let plugins = stage(&[]);
    let game = start(dir.path(), "game-1", &config_text(&plugins, &game));
    let proxy = format!(
        "mode = \"proxy\"\nbind = \"127.0.0.1\"\nport = {}\nonline-mode = false\ndata-dir = {data:?}\n\
         {}[cluster.games]\ngame-1 = \"{game_at}\"\n{otlp}",
        proxy_at.port(),
        cluster("proxy-1")
    );
    let proxy = start(dir.path(), "proxy-1", &proxy);

    let client = join(proxy_at).await;
    drop(client);
    stop(proxy).await;
    stop(game).await;
    stop(service).await;

    let got = collector.0.lock().unwrap();
    let join = got.spans.iter().find(|s| s.name == "player.join");
    let trace = &join.expect("the game instance traced the join").trace_id;
    let in_trace: Vec<_> = got.spans.iter().filter(|s| s.trace_id == *trace).collect();
    let span = |name: &str| {
        let found = in_trace.iter().find(|s| s.name == name);
        *found.unwrap_or_else(|| panic!("no {name} in the trace of the join"))
    };
    let login = span("player.login");
    let claim = span("cluster.claim");
    for (child, parent, sender) in [
        (span("player.login.decide"), login, "game-1"),
        (span("player.join"), login, "game-1"),
        (claim, span("player.join"), "service-1"),
    ] {
        assert_eq!(child.parent_span_id, parent.span_id, "{}", child.name);
        assert_eq!(got.senders[&child.span_id], sender, "{}", child.name);
    }
    assert_eq!(got.senders[&login.span_id], "proxy-1");
}
