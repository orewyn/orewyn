//! `mode = "service"`: runs a service instance until a signal.

use orewyn::config::Config;
use orewyn::instance::Service;

use crate::signals::Signals;

pub(crate) async fn run(config: &Config, signals: Signals) -> anyhow::Result<()> {
    let service = Service::start(config).await?;
    signals.wait().await?;
    service.shutdown().await;
    Ok(())
}
