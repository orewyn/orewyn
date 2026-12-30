//! The clock of a real instance. The other tests run a faster one (`common::clock`), so this
//! is what says that an instance ticks 20 times a second (ADR-0840). It gets the whole
//! machine (`.config/nextest.toml`).

use crate::common::clock;
use std::time::Duration;

use orewyn::instance::Instance;

use crate::common::building::{plain, providers, world};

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
    clock::sleep(Duration::from_secs(1)).await;
    let (began, before) = (clock::now(), stats.ticks());
    clock::sleep(Duration::from_secs(3)).await;
    let ticks = u32::try_from(stats.ticks() - before).expect("few ticks");
    let rate = f64::from(ticks) / clock::since(began).as_secs_f64();
    assert!((18.0..=21.0).contains(&rate), "{rate} ticks a second");
    instance.shutdown().await;
}
