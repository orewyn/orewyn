//! `host:instance`: what a plugin reads about its instance.

use crate::common;
use crate::common::clock::count_ticks;

use std::time::Duration;

use common::plugins::{self, stage};
use common::reload;
use orewyn::config::Mode;
use orewyn::tools::testclient::protocol::VERSION_NAME;

use super::status::status;

/// What the test plugin of `host:instance` reads on an instance with `online-mode` as given.
async fn motd_of(online: bool) -> String {
    let dir =
        common::packages::package_of("orewyn_test_instance").toggle("test:instance/slow", false);
    // Not `config_text` alone: it keeps the 20 ms of an instance, and a ping whose plugin
    // takes longer on a busy machine gets the default list.
    let mut config = plugins::config(&dir, "");
    if online {
        config.mode = Mode::Online;
    }
    let instance = orewyn::instance::Instance::start(&config)
        .await
        .inspect(count_ticks)
        .unwrap();
    let motd = status(&instance).await["description"].to_string();
    instance.shutdown().await;
    motd
}

#[tokio::test]
async fn a_plugin_reads_whether_the_instance_is_in_offline_mode() {
    assert!(motd_of(false).await.contains("offline mode: true"));
    assert!(motd_of(true).await.contains("offline mode: false"));
}

#[tokio::test]
async fn a_plugin_reads_the_tick_time_and_facts_about_the_instance() {
    let dir = common::packages::package_of("orewyn_test_instance");
    let instance = plugins::start(&dir, "max-players = 7\n[cluster]\nname = \"lobby-1\"").await;
    let mut micros = 0;
    // The average rises from zero while the slow plugin's ticks come in.
    for _ in 0..50 {
        let motd = status(&instance).await["description"].to_string();
        let fields: Vec<&str> = motd.split(';').collect();
        assert_eq!(fields[1], env!("CARGO_PKG_VERSION"), "{motd}");
        assert_eq!(fields[2], VERSION_NAME, "{motd}");
        assert_eq!(fields[3], "7", "{motd}");
        assert_eq!(fields[6], "test:instance,test:instance/slow", "{motd}");
        assert_eq!(
            fields[7], "test:instance 0.0.2,test:instance/slow 0.0.2",
            "{motd}"
        );
        assert_eq!(fields[8], "lobby-1", "{motd}");
        let rate: f64 = fields[5].parse().unwrap();
        assert!(rate > 0.0 && rate <= 20.0, "{motd}");
        micros = fields[4].parse::<u64>().unwrap();
        if micros >= 300 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(micros >= 300, "the slow ticks do not show: {micros} us");
    instance.shutdown().await;
}

/// The manifest of `test:instance` at `version`.
fn instance_manifest(version: &str) -> String {
    format!(
        "id = \"test:instance\"\nversion = \"{version}\"\n\
         [permissions]\nrequest = [\"host:log/write\", \"host:instance/read\", \
         \"host:schedule/timers\", \"host:settings/read\"]\n[events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n"
    )
}

#[tokio::test]
async fn a_plugin_that_is_reloaded_with_a_new_version_is_seen_with_it() {
    common::logs::capture();
    let package = "orewyn_test_instance";
    let dir = stage(&[(package, &[instance_manifest("1.0.0")])]);
    let mut run = reload::start(dir, "").await;
    run.wait_for(";test:instance 1.0.0;;").await;
    run.dir.put(
        &format!("0-{package}.wasm"),
        package,
        &[instance_manifest("1.1.0")],
    );
    run.wait_for(";test:instance 1.1.0;;").await;
    run.shutdown().await;
}
