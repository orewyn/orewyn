//! The text of a plugin in the instance's own log lines is cut and limited.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use orewyn::kernel::{Command, PluginFault, Sender, TickOutput, WriteColumn};

use crate::common::logs;
use crate::kernel::common::{manifest, plugin, start, until};
use crate::kernel::fixtures::CreateVoid;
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

#[tokio::test]
async fn what_a_refusal_repeats_is_cut_and_limited() {
    logs::capture();
    let calls = Arc::new(AtomicU32::new(0));
    let count = Arc::clone(&calls);
    let (slot, _) = plugin(manifest("t:noisy", PLAYERS), move |_| {
        count.fetch_add(1, Ordering::Relaxed);
        Ok(TickOutput {
            commands: vec![Command::Raise {
                event: "raise ".repeat(2000),
                payload: Vec::new(),
            }],
            writes: vec![WriteColumn {
                query: "query ".repeat(2000),
                component: String::new(),
                data: Vec::new(),
            }],
            ..TickOutput::default()
        })
    });
    let running = start(vec![slot], 3);
    until(|| calls.load(Ordering::Relaxed) >= 100).await;
    drop(running);

    let lines = logs::lines();
    let said: Vec<&String> = lines
        .iter()
        .filter(|l| l.contains("raise raise") || l.contains("query query"))
        .collect();
    // Both share the 100 refusals of the plugin.
    assert_eq!(said.len(), 100);
    assert!(said.iter().all(|l| l.contains("[cut]") && l.len() < 4400));
    assert!(logs::has_line(&["t:noisy", "too many log lines"]));
}

#[tokio::test]
async fn the_id_of_a_world_that_a_plugin_makes_is_cut() {
    logs::capture();
    let running = start(Vec::new(), 3);
    let id = format!("t:{}", "long".repeat(2000));
    let by = Sender {
        call: 0,
        plugin: "t:builder",
    };
    running
        .worlds
        .create_void(&by, &id, (0.5, 64.0, 0.5))
        .unwrap();
    until(|| running.worlds.row(&id).is_some()).await;
    until(|| logs::has_line(&["world loaded", "longlong"])).await;
    let cut = logs::lines()
        .into_iter()
        .filter(|l| l.contains("longlong"))
        .all(|l| l.contains("[cut]") && l.len() < 4400);
    assert!(cut);
}
