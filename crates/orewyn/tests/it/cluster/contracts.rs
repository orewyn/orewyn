//! A cluster-scope contract (ADR i1075): its provider runs on the service instance, and the
//! game instances share its state.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

use std::path::Path;
use std::time::Duration;

use orewyn::instance::replay::{header, run};
use orewyn::instance::{Instance, Service};
use orewyn::kernel::replay::{MemorySink, RecordingRequest, read};
use orewyn::net::link::{Role, certs};

use crate::common::plugins::{Dir, config, package_of};
use crate::common::{logs, user_cache};

const WAIT: Duration = Duration::from_secs(30);

fn certificates(dir: &Path) {
    certs::create_ca(dir).unwrap();
    for (instance, role) in [
        ("service-1", Role::Service),
        ("game-1", Role::Game),
        ("game-2", Role::Game),
    ] {
        certs::issue(dir, &instance.parse().unwrap(), role, 1).unwrap();
    }
}

async fn service(certs: &Path, plugins: &Dir) -> Service {
    let extra = format!(
        "mode = \"service\"\n[service]\npath = '{}'\n[cluster]\nname = \"service-1\"\n\
         certificates = '{}'\nlisten = \"127.0.0.1:0\"\n",
        certs.join("service.db").display(),
        certs.display(),
    );
    Service::start(&config(plugins, &extra)).await.unwrap()
}

fn game(certs: &Path, plugins: &Dir, name: &str, service: &Service) -> orewyn::config::Config {
    let extra = format!(
        "user-cache-file = {:?}\nmode = \"game\"\n[cluster]\nname = \"{name}\"\n\
         certificates = '{}'\nlisten = \"127.0.0.1:0\"\noutbox = '{}'\n\
         [cluster.service]\nservice-1 = \"{}\"\n",
        user_cache(),
        certs.display(),
        certs.join(format!("{name}.db")).display(),
        service.local_addr(),
    );
    config(plugins, &extra)
}

/// Runs `command` and waits for the log line that answers it.
async fn answer(instance: &Instance, command: &str, expected: &str) {
    let from = logs::lines().len();
    instance.command(command);
    let start = format!("well {command} answered ");
    for _ in 0..600 {
        if let Some(line) = logs::lines()[from..].iter().find(|l| l.contains(&start)) {
            assert!(line.contains(expected), "{command}: {line}");
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("`{command}` was not answered: {:#?}", logs::lines());
}

async fn linked(instance: &Instance, up: bool) {
    let mut linked = instance.service_linked();
    let changed = linked.wait_for(|linked| *linked == up);
    let _ = tokio::time::timeout(WAIT, changed).await.unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn two_game_instances_share_the_state_of_a_provider_on_the_service() {
    logs::capture();
    let dir = tempfile::tempdir().unwrap();
    certificates(dir.path());
    // Kept until the end: the service reloads when its packages go.
    let wells = package_of("orewyn_test_well");
    let cluster = service(dir.path(), &wells).await;
    assert_eq!(cluster.load_report().loaded, ["test:well"]);

    let users = package_of("orewyn_test_well_user");
    let first = game(dir.path(), &users, "game-1", &cluster);
    let sink = MemorySink::new();
    let mut recorded = header(&first);
    recorded.full = true;
    let recording = RecordingRequest {
        sink: Box::new(sink.writer()),
        header: recorded,
    };
    let one = Instance::start_recorded(&first, Vec::new(), Some(recording))
        .await
        .unwrap();
    let second = game(dir.path(), &users, "game-2", &cluster);
    let two = Instance::start(&second).await.unwrap();
    linked(&one, true).await;
    linked(&two, true).await;

    answer(&one, "draw 3", "Ok(U32(7))").await;
    answer(&two, "draw 4", "Ok(U32(3))").await;
    answer(&one, "draw 5", r#"Err(Failed("only 3 litres left"))"#).await;
    answer(
        &one,
        "ask greet",
        "Err(Refused(\"the function takes a handle",
    )
    .await;
    answer(&two, "ask spill", "Err(Refused(").await;

    // With no service instance a call does not run, and the game goes on.
    cluster.shutdown().await;
    linked(&one, false).await;
    answer(&one, "draw 1", "Err(Unavailable(").await;

    one.shutdown().await;
    two.shutdown().await;
    let file = read(&sink.bytes()).unwrap();
    let outcome = run(&first, &file, Vec::new(), true).unwrap();
    assert_eq!(outcome.divergence, None, "a replay calls nothing");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cluster_service_that_is_not_approved_keeps_the_plugin_off() {
    let dir = tempfile::tempdir().unwrap();
    certificates(dir.path());
    let wells = package_of("orewyn_test_well");
    let cluster = service(dir.path(), &wells).await;
    let users = package_of("orewyn_test_well_user").withhold("test:well-user", "test:well/api");
    let one = Instance::start(&game(dir.path(), &users, "game-1", &cluster))
        .await
        .unwrap();
    assert_eq!(
        one.load_report().disabled,
        [(
            "test:well-user".to_owned(),
            "permissions not approved: test:well/api".to_owned()
        )]
    );
    one.shutdown().await;
    cluster.shutdown().await;
}
