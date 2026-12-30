//! What the log says of the start of the plugins.

use crate::common::logs;
use crate::common::plugins::{self, pings, stage};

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
