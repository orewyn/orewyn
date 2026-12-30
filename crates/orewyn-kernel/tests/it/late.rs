//! A call in step never keeps the tick: the tick waits for it at most the hard deadline, and
//! not at all for the next ones while the handler goes on
//! ([ADR-0790](../../../../docs/adr/ADR-0790-plugins-run-on-threads-with-inboxes.md)).

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use orewyn_model::clock::{Clock as _, SystemClock};

use crate::common;

use common::{decides, manifest, on_ping, parts_full, ping, plugin, set, text};
use orewyn_kernel::{EventSettings, Kernel};
use orewyn_model::model::{Text, WorldSet};

/// How long the first call sleeps.
const SLEEP: Duration = Duration::from_millis(1500);

#[tokio::test]
async fn a_plugin_that_sleeps_costs_a_tick_one_deadline_at_most() {
    let first = AtomicBool::new(true);
    let body = "[events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n";
    let (slot, _) = plugin(manifest("t:sleeper", body), move |input| {
        if !input.decide.is_empty() && first.swap(false, Ordering::Relaxed) {
            #[allow(clippy::disallowed_methods, reason = "a slow plugin")]
            orewyn_model::clock::sleep_blocking(SLEEP);
        }
        Ok(decides(on_ping(input, || vec![set("motd", text("awake"))])))
    });
    let (mut parts, link) =
        parts_full(vec![slot], WorldSet::default(), 3, EventSettings::default());
    parts.config.call_deadline = Some(Duration::from_millis(100));
    let kernel = Kernel::start(parts).unwrap();
    let awake = Some(Text::plain("awake"));
    let started = SystemClock.now();
    // The first waits the deadline out, and the others do not wait at all.
    for _ in 0..20 {
        assert_ne!(ping(&link).await.motd, awake);
    }
    assert!(
        SystemClock.since(started) < SLEEP,
        "{:?}",
        SystemClock.since(started)
    );
    // The plugin was not stopped: it decides again once its handler has ended.
    while ping(&link).await.motd != awake {
        assert!(
            SystemClock.since(started) < Duration::from_secs(30),
            "no decision"
        );
    }
    kernel.shutdown();
}
