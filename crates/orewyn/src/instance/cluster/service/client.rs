//! The link of a game instance to the service instance.

use std::time::Duration;

use anyhow::Context as _;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::config::{Cluster, Config};
use crate::instance::cluster::{dial, identity};
use crate::net::link::{Identity, InstanceName, Role};

/// The first and the longest wait before the service instance is dialled again.
const RETRY: (Duration, Duration) = (Duration::from_millis(200), Duration::from_secs(10));

/// The link of a game instance to its service instance, not started yet.
pub(in crate::instance) struct ServiceLink(Option<(Identity, InstanceName, String)>);

impl ServiceLink {
    /// Reads what the link needs, so that a bad name or certificate stops the
    /// start before anything runs.
    pub(in crate::instance) fn prepare(config: &Config) -> anyhow::Result<Self> {
        let Cluster::Game {
            member,
            service: Some((name, address)),
            ..
        } = &config.cluster
        else {
            return Ok(Self(None));
        };
        let identity = identity(member, Role::Game)?;
        let name = name.parse().context("cluster.service")?;
        Ok(Self(Some((identity, name, address.clone()))))
    }

    /// Keeps the instance linked, if the config names a service instance. The
    /// start does not wait for it: the game goes on while the service is down.
    /// The answer says whether the link is up.
    pub(in crate::instance) fn start(
        self,
        shutdown: &CancellationToken,
        tasks: &TaskTracker,
    ) -> watch::Receiver<bool> {
        let (up, linked) = watch::channel(false);
        if let Some((identity, name, address)) = self.0 {
            let stop = shutdown.clone();
            tasks.spawn(async move {
                stop.run_until_cancelled(keep(identity, name, address, up))
                    .await;
            });
        }
        linked
    }
}

/// Runs until its task is cancelled.
#[allow(clippy::infinite_loop, reason = "the caller cancels it")]
async fn keep(identity: Identity, name: InstanceName, address: String, up: watch::Sender<bool>) {
    let mut wait = RETRY.0;
    loop {
        match dial(&identity, &name, Role::Service, &address).await {
            Ok(link) => {
                wait = RETRY.0;
                tracing::info!(service = %name, "service instance linked");
                let (_sender, mut receiver) = link.split();
                up.send_replace(true);
                // No service has a message yet, so a message ends the link.
                let ended = receiver.recv().await;
                up.send_replace(false);
                let why = ended.err().map(|e| e.to_string()).unwrap_or_default();
                tracing::warn!(service = %name, why, "service instance unlinked");
            }
            Err(e) => tracing::warn!(service = %name, %address, "cannot link: {e}"),
        }
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(RETRY.1);
    }
}
