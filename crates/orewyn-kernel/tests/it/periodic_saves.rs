//! No tick waits for a periodic save, and a plugin whose save still runs is not asked again
//! ([ADR-3793](../../../../docs/adr/ADR-3793-no-tick-waits-for-a-periodic-save.md)).

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use orewyn_kernel::{
    EventSettings, Kernel, PluginFault, PluginInstance, PluginSlot, TickInput, TickOutput,
    TrapSignal,
};
use orewyn_model::clock::{self, Clock as _, SystemClock};
use orewyn_model::model::WorldSet;

use crate::common::{manifest, parts_full};

const PATIENCE: Duration = Duration::from_secs(30);

/// A plugin whose save says that it started, and then waits to be released.
struct Slow {
    started: Sender<()>,
    release: Receiver<()>,
    saves: Arc<AtomicU32>,
}

impl PluginInstance for Slow {
    fn tick(&mut self, _: TickInput) -> Result<TickOutput, PluginFault> {
        Ok(TickOutput::default())
    }

    fn take_traps(&mut self) -> u32 {
        0
    }

    fn report_traps(&mut self, _: &TrapSignal) {}

    fn periodic_save(&mut self) {
        self.saves.fetch_add(1, Ordering::Relaxed);
        let _ = self.started.send(());
        let _ = self.release.recv();
    }
}

fn slow(id: &str) -> (PluginSlot, Receiver<()>, Sender<()>, Arc<AtomicU32>) {
    let (started, starts) = channel();
    let (release, held) = channel();
    let saves = Arc::new(AtomicU32::new(0));
    let plugin = Slow {
        started,
        release: held,
        saves: Arc::clone(&saves),
    };
    let slot = PluginSlot::new(manifest(id, ""), Box::new(plugin));
    (slot, starts, release, saves)
}

#[test]
fn ticks_go_on_while_saves_run_and_a_saving_plugin_is_not_asked_again() {
    let (a, a_starts, a_release, a_saves) = slow("t:a");
    let (b, b_starts, b_release, b_saves) = slow("t:b");
    let (mut parts, _link) =
        parts_full(vec![a, b], WorldSet::default(), 3, EventSettings::default());
    parts.config.call_deadline = Some(Duration::from_millis(20));
    parts.config.save_interval = 4;
    parts.config.plugin_threads = 2;
    let kernel = Kernel::start(parts).unwrap();
    // Both saves run at once: neither has ended.
    a_starts.recv_timeout(PATIENCE).unwrap();
    b_starts.recv_timeout(PATIENCE).unwrap();
    // The ticks go on over many intervals, and post no second save.
    let from = kernel.stats().ticks();
    let deadline = SystemClock.now() + PATIENCE;
    while kernel.stats().ticks() < from + 20 {
        assert!(SystemClock.now() < deadline, "the tick waits for a save");
        clock::sleep_blocking(Duration::from_millis(10));
    }
    assert_eq!(a_saves.load(Ordering::Relaxed), 1);
    assert_eq!(b_saves.load(Ordering::Relaxed), 1);
    // A save that has ended is followed by the next.
    a_release.send(()).unwrap();
    a_starts.recv_timeout(PATIENCE).unwrap();
    // The stop waits for the saves that run, which end with the senders.
    drop((a_release, b_release));
    kernel.shutdown();
}
