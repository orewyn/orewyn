//! Small parts of a start.

use std::sync::Arc;

use crate::clock::Clock;
use crate::config::Config;
use crate::instance::cluster;
use crate::instance::config_watch::ConfigWatch;
use crate::instance::health::Health;
use crate::instance::metrics::Metrics;

/// What an instance with worlds does before all else: the health listener, which answers
/// that the instance is starting, and a first read of the config file.
pub(super) fn first(
    config: &Config,
    clock: Arc<dyn Clock>,
) -> anyhow::Result<(Health, Option<Box<ConfigWatch>>)> {
    cluster::refuse_without_worlds(config)?;
    Ok((Health::start(config, clock)?, ConfigWatch::prepare(config)))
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
