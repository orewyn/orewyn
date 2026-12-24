//! A failed test leaves a replay of its instance in `target/replays/`.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::plugins;
use common::replays::{motd_plugin, traffic};
use orewyn::instance::replay::run;
use orewyn::config::Config;
use orewyn::kernel::replay::read;

#[test]
fn a_failed_test_leaves_a_replay_that_runs_again() {
    let result = std::thread::Builder::new()
        .name("failing_probe_for_replay".to_owned())
        .spawn(|| {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async {
                let dir = motd_plugin();
                let instance = plugins::start(&dir, "").await;
                traffic(instance.local_addr()).await;
                assert_eq!(1, 2, "the probe fails on purpose");
            });
        })
        .unwrap()
        .join();
    // A probe that fails before its own assertion leaves no usable recording: say why.
    let why = result.expect_err("the probe must fail");
    let why = why.downcast_ref::<String>().map_or("", String::as_str);
    assert!(
        why.contains("the probe fails on purpose"),
        "the probe failed for another reason: {why}"
    );
    let out = common::replays::out_dir();
    let file =
        read(&std::fs::read(out.join("failing_probe_for_replay.orewynrpl")).unwrap()).unwrap();
    assert!(file.ticks.len() > 5);
    let text = std::fs::read_to_string(out.join("failing_probe_for_replay.toml")).unwrap();
    assert!(out.join("failing_probe_for_replay-plugins").is_dir());
    let outcome = run(&Config::from_toml(&text).unwrap(), &file, Vec::new(), true).unwrap();
    assert_eq!(
        outcome.divergence, None,
        "the replay shows what the failed run did"
    );
    for name in [
        "failing_probe_for_replay.orewynrpl",
        "failing_probe_for_replay.toml",
    ] {
        let _ = std::fs::remove_file(out.join(name));
    }
    let _ = std::fs::remove_dir_all(out.join("failing_probe_for_replay-plugins"));
}
