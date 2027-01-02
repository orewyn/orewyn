//! What an instance watches beside its ticks: the link to the service instance, the
//! plugin folder and the config file.

use tokio_util::sync::CancellationToken;

use crate::config::Config;
use crate::instance::metrics::Metrics;
use crate::instance::{config_watch, folder_watch};
use crate::model::EdgeLink;
use crate::plugin::host::Host;

/// Counts the link of a game instance to its service instance.
pub(super) fn measure_link(
    metrics: &mut Metrics,
    front_instance: bool,
    service: &tokio::sync::watch::Receiver<bool>,
) {
    if !front_instance {
        let linked = service.clone();
        metrics.of_links(move || usize::from(*linked.borrow()));
    }
}

/// Watches the plugin folder for what a save writes there, and the config file.
pub(super) fn watch(
    edits: Option<Box<config_watch::ConfigWatch>>,
    config: &Config,
    host: &Host,
    link: EdgeLink,
    stop: CancellationToken,
) -> impl Future<Output = ()> + Send + use<> {
    let folder = folder_watch::start(
        &config.plugins.dir,
        host.worlds(),
        link.clone(),
        stop.clone(),
    );
    let file = async move {
        if let Some(edits) = edits {
            edits.run(link, stop).await;
        }
    };
    async move {
        tokio::join!(folder, file);
    }
}
