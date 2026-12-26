//! The error of a failing plugin is cut and limited in the instance's log.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use orewyn::kernel::PluginFault;

use crate::common::logs;
use crate::kernel::common::{manifest, plugin, start};
use crate::kernel::native::PLAYERS;

#[tokio::test]
async fn the_error_of_a_plugin_that_fails_each_tick_is_cut_and_limited() {
    logs::capture();
    let calls = Arc::new(AtomicU32::new(0));
    let count = Arc::clone(&calls);
    let (slot, _) = plugin(manifest("t:sulk", PLAYERS), move |_| {
        count.fetch_add(1, Ordering::Relaxed);
        Err(PluginFault::Failed("sulk ".repeat(2000)))
    });
    let running = start(vec![slot], 3);
    while calls.load(Ordering::Relaxed) < 150 {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    drop(running);

    let lines = logs::lines();
    let errors: Vec<&String> = lines.iter().filter(|l| l.contains("sulk sulk")).collect();
    assert_eq!(errors.len(), 100);
    assert!(errors.iter().all(|l| l.contains("[cut]") && l.len() < 4400));
    assert!(logs::has_line(&["t:sulk", "too many log lines"]));
}
