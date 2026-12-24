//! `mode = "proxy"`: runs a proxy instance until a signal.

use orewyn::config::Config;
use orewyn::instance::Proxy;

use crate::signals::Signals;

pub(crate) async fn run(config: &Config, signals: Signals) -> anyhow::Result<()> {
    let proxy = Proxy::start(config).await?;
    signals.wait().await?;
    proxy.shutdown().await;
    Ok(())
}
