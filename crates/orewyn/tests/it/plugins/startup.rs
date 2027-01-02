//! What the log says of the start of the plugins.

use crate::common::logs;
use crate::common::plugins::{self, manifest, pings, stage};
use crate::common::status::motd;

#[tokio::test]
async fn each_plugin_logs_how_long_its_start_took_in_plugin_id_order() {
    logs::capture();
    let ids = ["test:start/a", "test:start/b", "test:start/c"];
    let fields = ["max", "online", "motd"];
    let manifests: Vec<String> = ids
        .iter()
        .zip(fields)
        .rev()
        .map(|(id, field)| pings(id, &[field], &[], ""))
        .collect();
    let dir = stage(&[("orewyn_test_behaviors", &manifests)]);
    let instance = plugins::start(&dir, "").await;
    let started: Vec<String> = logs::lines()
        .into_iter()
        .filter(|l| l.contains("the plugin started"))
        .collect();
    instance.shutdown().await;
    assert_eq!(started.len(), ids.len(), "{started:?}");
    for (line, id) in started.iter().zip(ids) {
        assert!(line.contains(id), "{started:?}");
        assert!(line.contains("minecraft.operation.duration="), "{line}");
    }
}

#[tokio::test]
async fn plugins_of_one_package_each_keep_their_own_permissions_and_name() {
    logs::capture();
    let unasked = manifest("test:unasked", "");
    let manifests = [
        pings("test:early", &[], &[], ""),
        pings("test:logger", &["motd"], &[], ""),
        unasked,
    ];
    let dir = stage(&[("orewyn_test_behaviors", &manifests)]);
    let instance = plugins::start(&dir, "").await;
    assert_eq!(motd(&instance).await, "logged");
    assert!(logs::has_line(&[
        "plugin.id=test:logger",
        "hello from the logger plugin"
    ]));
    let off = &instance.load_report().disabled;
    assert_eq!(off.len(), 1, "{off:?}");
    assert!(off[0].1.contains("host:log/write"), "{off:?}");
    instance.shutdown().await;
}
