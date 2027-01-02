//! The tick as an event: who hears it, and the one that a plugin behind gets
//! ([ADR-1990](../../../../docs/adr/ADR-1990-the-tick-is-an-event.md)).

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::common;

use crate::native::PLAYERS;
use common::{
    Native, decides, join_rx, manifest, on_ping, parts_full, ping, plugin, set, start, text,
    ticks_pass, until,
};
use orewyn_kernel::{EventSettings, Kernel, PluginSlot, TickOutput};
use orewyn_model::model::WorldSet;

const SUBSCRIBED: &str = "[events.\"orewyn:instance/tick\"]\n";

/// The number and the count of each tick event that a plugin got.
type Heard = Arc<Mutex<Vec<(u64, u32)>>>;

fn listener(id: &str, body: &str) -> (PluginSlot, Heard) {
    let heard = Heard::default();
    let sink = Arc::clone(&heard);
    let (slot, _) = plugin(manifest(id, body), move |input| {
        if let Some(ticks) = input.ticked {
            sink.lock().unwrap().push((input.tick, ticks));
        }
        Ok(TickOutput::default())
    });
    (slot, heard)
}

#[tokio::test]
async fn only_a_subscriber_hears_the_tick_and_it_hears_every_one() {
    let (slot, heard) = listener("t:a", SUBSCRIBED);
    // A query alone calls nothing.
    let calls = Arc::new(AtomicU32::new(0));
    let count = Arc::clone(&calls);
    let native = Native {
        handler: Box::new(move |_| {
            count.fetch_add(1, Ordering::Relaxed);
            Ok(TickOutput::default())
        }),
        traps: Arc::default(),
        signal: None,
        ticks: false,
    };
    let quiet = PluginSlot::new(manifest("t:b", PLAYERS), Box::new(native));
    let run = start(vec![slot, quiet], 3);
    until(|| heard.lock().unwrap().len() >= 5).await;
    run.kernel.shutdown();
    let heard = heard.lock().unwrap();
    let first: Vec<_> = heard.iter().take(5).copied().collect();
    assert_eq!(first, [(1, 1), (2, 1), (3, 1), (4, 1), (5, 1)]);
    assert_eq!(calls.load(Ordering::Relaxed), 0);
}

#[tokio::test]
async fn a_plugin_stopped_for_five_ticks_gets_one_event_for_them() {
    let heard = Heard::default();
    let sink = Arc::clone(&heard);
    let (release, held) = channel::<()>();
    let first = AtomicBool::new(true);
    let body = format!("[events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n{SUBSCRIBED}");
    let (slot, _) = plugin(manifest("t:a", &body), move |input| {
        if let Some(ticks) = input.ticked {
            sink.lock().unwrap().push((input.tick, ticks));
        }
        if !input.decide.is_empty() && first.swap(false, Ordering::Relaxed) {
            let _ = held.recv();
        }
        Ok(decides(on_ping(input, || vec![set("motd", text("awake"))])))
    });
    let (mut parts, link) =
        parts_full(vec![slot], WorldSet::default(), 3, EventSettings::default());
    parts.config.call_deadline = Some(Duration::from_millis(20));
    let kernel = Kernel::start(parts).unwrap();
    until(|| !heard.lock().unwrap().is_empty()).await;
    // The handler of this ping goes on until it is released.
    ping(&link).await;
    let stopped_at = kernel.stats().ticks();
    until(|| kernel.stats().ticks() >= stopped_at + 5).await;
    let before = heard.lock().unwrap().len();
    release.send(()).unwrap();
    until(|| heard.lock().unwrap().len() > before).await;
    kernel.shutdown();
    let heard = heard.lock().unwrap();
    let (tick, ticks) = heard[before];
    assert!(ticks >= 5, "{heard:?}");
    // It stands for every tick since the last event, and no tick is told twice.
    assert_eq!(tick - u64::from(ticks), heard[before - 1].0, "{heard:?}");
}

#[tokio::test]
async fn a_plugin_that_sleeps_while_nobody_is_online_hears_no_tick_then() {
    let body = "[events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n[events.\"orewyn:instance/tick\"]\nwhen = \"players-online\"\n";
    let (slot, heard) = listener("t:a", body);
    let (other, always) = listener("t:b", SUBSCRIBED);
    let run = start(vec![slot, other], 3);
    ticks_pass(&run.kernel, 5).await;
    assert_eq!(heard.lock().unwrap().len(), 0);

    let (player, _rx) = join_rx(&run.link, "Alex");
    until(|| heard.lock().unwrap().len() >= 3).await;
    // The sleep is not counted.
    assert_eq!(heard.lock().unwrap()[0].1, 1, "{heard:?}");

    run.link.left(player);
    ticks_pass(&run.kernel, 3).await;
    let (count, others) = (heard.lock().unwrap().len(), always.lock().unwrap().len());
    ticks_pass(&run.kernel, 5).await;
    assert_eq!(heard.lock().unwrap().len(), count, "{heard:?}");
    assert!(always.lock().unwrap().len() >= others + 5);

    // A call for something else wakes it, so that it can finish what the call left.
    ping(&run.link).await;
    until(|| heard.lock().unwrap().len() > count).await;
    run.kernel.shutdown();
}
