//! The clock of a real instance. The other tests run a faster one (`common::clock`), so this
//! is what says that an instance ticks 20 times a second (ADR-0840). It gets the whole
//! machine (`.config/nextest.toml`).

use crate::common::clock;
use orewyn_model::clock::{Clock, SystemClock};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::kernel::KernelStats;

use crate::common::building::{plain, providers, world};
use crate::common::movement::PATIENCE;

/// Waits until the instance has begun `ticks` ticks.
async fn reaches(stats: &KernelStats, ticks: u64) {
    let began = SystemClock.now();
    while stats.ticks() < ticks {
        assert!(
            (SystemClock.now() - began) < PATIENCE,
            "only {} ticks",
            stats.ticks()
        );
        clock::sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test]
async fn an_instance_ticks_twenty_times_a_second() {
    let mut config = plain(&world("survival", 0.5, None));
    config.tick_length = orewyn::config::Config::default().tick_length;
    let providers = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .expect("instance starts");
    let stats = instance.kernel_stats();
    // The first ticks load the spawn and may be late.
    reaches(&stats, 20).await;
    let (began, before) = (SystemClock.now(), stats.ticks());
    // Three seconds of ticks at the right rate: a slow clock takes longer to make them.
    reaches(&stats, before + 60).await;
    let ticks = u32::try_from(stats.ticks() - before).expect("few ticks");
    let rate = f64::from(ticks) / (SystemClock.now() - began).as_secs_f64();
    assert!((18.0..=21.0).contains(&rate), "{rate} ticks a second");
    instance.shutdown().await;
}
