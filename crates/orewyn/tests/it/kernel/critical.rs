//! A plugin that is in use stays on, with native plugins.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::kernel::common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use common::{ping, plugin_with_traps, start, until};
use orewyn::kernel::PluginFault;
use orewyn::plugin::Manifest;

#[tokio::test]
async fn only_a_plugin_that_is_in_use_stays_on_after_many_traps() {
    // A claim on blocks is in use; a generator that no world takes is not.
    let claims = Manifest::parse(
        "id = \"a:claims\"\nversion = \"1.0.0\"\nkind = \"extension\"\n\
         [events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\"]\n\
         [blocks]\n\"minecraft:wheat\" = [\"random-tick\"]\n",
    )
    .unwrap();
    let unused = Manifest::parse(
        "id = \"b:generator\"\nversion = \"1.0.0\"\nkind = [\"foundation\", \"extension\"]\n\
         [provides]\n\"orewyn:world-gen/api\" = \"0.2\"\n\
         [events.\"orewyn:status/ping\"]\nsets = [\"max\"]\n",
    )
    .unwrap();
    let trapping = |manifest| {
        let counter = Arc::new(AtomicU32::new(0));
        let bump = Arc::clone(&counter);
        plugin_with_traps(manifest, counter, move |_| {
            bump.fetch_add(1, Ordering::Relaxed);
            Err(PluginFault::Trap("deadline".to_owned()))
        })
        .0
    };
    let run = start(vec![trapping(claims), trapping(unused)], 3);
    let stats = run.kernel.stats();
    for _ in 0..100 {
        let _ = ping(&run.link).await;
    }
    until(|| !stats.failing_plugins().is_empty()).await;
    let off: Vec<String> = stats
        .disabled_plugins()
        .into_iter()
        .map(|(p, _)| p)
        .collect();
    assert_eq!(off, ["b:generator"]);
    assert_eq!(
        stats.critical_plugins(),
        [("a:claims".to_owned(), "claims blocks".to_owned())]
    );
    assert_eq!(stats.failing_plugins()[0].0, "a:claims");
    run.kernel.shutdown();
}
