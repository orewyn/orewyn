//! Small parts of a start.

use std::sync::Arc;

use crate::clock::Clock;
use crate::config::Config;
use crate::instance::cluster;
use crate::instance::health::Health;
use crate::instance::metrics::Metrics;

/// The health listener of an instance with worlds. It starts before all else,
/// so that it answers that the instance is starting.
pub(super) fn health(config: &Config, clock: Arc<dyn Clock>) -> anyhow::Result<Health> {
    cluster::refuse_without_worlds(config)?;
    Health::start(config, clock)
}

/// Counts the link of a game instance to the service instance.
pub(super) fn count_link(
    metrics: &mut Metrics,
    front_instance: bool,
    linked: &tokio::sync::watch::Receiver<bool>,
) {
    if !front_instance {
        let linked = linked.clone();
        metrics.of_links(move || usize::from(*linked.borrow()));
    }
}
