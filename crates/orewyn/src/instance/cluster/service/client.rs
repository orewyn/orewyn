//! The link of a game instance to the service instance.

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::config::{Cluster, Config};
use crate::instance::cluster::PlayerHolds;
use crate::instance::cluster::calls::Calls;
use crate::instance::cluster::chat::{Chat, Peers};
use crate::instance::cluster::outbox::{Outbox, send};
use crate::instance::cluster::protocol::{CLAIMS, WRITES};
use crate::instance::cluster::shared_lists::{self, Incoming};
use crate::instance::cluster::{dial, identity, versions_of};
use crate::model::access::{Access, SharedEntry};
use crate::model::{ClusterSaid, EdgeLink};
use crate::net::link::{Identity, InstanceName, Link, Role, Versions};

/// The first and the longest wait before the service instance is dialled again.
const RETRY: (Duration, Duration) = (Duration::from_millis(200), Duration::from_secs(10));

/// The chat lines that wait for the link; more than a tick can make.
const CHAT_WAITING: usize = 256;

/// The link of a game instance to its service instance, not started yet.
pub(in crate::instance) struct ServiceLink(Option<Target>);

struct Target {
    identity: Identity,
    /// The versions of the link messages that this instance speaks.
    versions: Versions,
    name: InstanceName,
    address: String,
    outbox: Outbox,
    access: Arc<Access>,
    /// The changes of the operators and bans that were made here.
    changes: mpsc::Receiver<Vec<SharedEntry>>,
    chat: (mpsc::Sender<ClusterSaid>, mpsc::Receiver<ClusterSaid>),
    clock: Arc<dyn crate::clock::Clock>,
}

impl ServiceLink {
    /// Reads what the link needs, so that a bad name, certificate or outbox
    /// file stops the start before anything runs.
    pub(in crate::instance) async fn prepare(
        config: &Config,
        access: &Arc<Access>,
        clock: Arc<dyn crate::clock::Clock>,
    ) -> anyhow::Result<Self> {
        let Cluster::Game {
            member,
            service: Some((name, address)),
            outbox,
            ..
        } = &config.cluster
        else {
            return Ok(Self(None));
        };
        Ok(Self(Some(Target {
            identity: identity(member, Role::Game)?,
            versions: versions_of(member),
            name: name.parse().context("cluster.service")?,
            address: address.clone(),
            outbox: Outbox::open(outbox).await.context("cluster.outbox")?,
            access: Arc::clone(access),
            changes: access.share(),
            chat: mpsc::channel(CHAT_WAITING),
            clock,
        })))
    }

    /// Where writes to the service instance go, if the config names one.
    pub(in crate::instance) fn outbox(&self) -> Option<Outbox> {
        self.0.as_ref().map(|target| target.outbox.clone())
    }

    /// Where what is said to the other game instances goes, if the config
    /// names a service instance.
    pub(in crate::instance) fn chat(&self) -> Option<mpsc::Sender<ClusterSaid>> {
        self.0.as_ref().map(|target| target.chat.0.clone())
    }

    /// Keeps the instance linked, if the config names a service instance. The
    /// start does not wait for it: the game goes on while the service is down.
    /// The calls of the plugins go over it, and are refused while it is down.
    /// The answer says whether the link is up, and ends the link: not with the
    /// instance's other tasks, because the last saves go over it.
    pub(in crate::instance) fn start(
        self,
        players: Option<PlayerHolds>,
        calls: Calls,
        kernel: EdgeLink,
    ) -> (watch::Receiver<bool>, ServiceEnd) {
        let (up, linked) = watch::channel(false);
        let end = ServiceEnd {
            stop: CancellationToken::new(),
            tasks: TaskTracker::new(),
            players,
        };
        if let Some(target) = self.0 {
            let stop = end.stop.clone();
            end.tasks
                .spawn(keep(target, end.players.clone(), up, stop, (calls, kernel)));
        } else {
            let stop = end.stop.clone();
            end.tasks.spawn(async move {
                let refused = calls.refuse_all("cluster.service is not set");
                stop.run_until_cancelled(refused).await;
            });
        }
        (linked, end)
    }
}

/// What a stop of a game instance ends last.
pub(in crate::instance) struct ServiceEnd {
    stop: CancellationToken,
    tasks: TaskTracker,
    players: Option<PlayerHolds>,
}

impl ServiceEnd {
    /// Gives up the players, after the last save, and ends the link.
    pub(in crate::instance) async fn close(self) {
        if let Some(players) = &self.players {
            players.close().await;
        }
        self.stop.cancel();
        self.tasks.close();
        self.tasks.wait().await;
    }
}

/// Runs until its task is cancelled.
async fn keep(
    target: Target,
    players: Option<PlayerHolds>,
    up: watch::Sender<bool>,
    stop: CancellationToken,
    (calls, kernel): (Calls, EdgeLink),
) {
    let Target {
        identity,
        versions,
        name,
        address,
        outbox,
        access,
        mut changes,
        chat,
        clock,
    } = target;
    let chat = Chat::new(chat.1, kernel);
    let running = async {
        let takes = (&access, players.as_ref());
        let links = links(
            (identity, versions, clock),
            name,
            address,
            &outbox,
            takes,
            up,
            (calls, chat),
        );
        tokio::join!(links, shared_lists::forward(&outbox, &mut changes));
    };
    Box::pin(stop.run_until_cancelled(running)).await;
    // A change that was made right before the stop is still to be kept.
    while let Ok(entries) = changes.try_recv() {
        shared_lists::write(&outbox, entries).await;
    }
}

#[allow(clippy::infinite_loop, reason = "the caller cancels it")]
async fn links(
    (identity, versions, clock): (Identity, Versions, Arc<dyn crate::clock::Clock>),
    name: InstanceName,
    address: String,
    outbox: &Outbox,
    (access, players): (&Arc<Access>, Option<&PlayerHolds>),
    up: watch::Sender<bool>,
    (mut calls, mut chat): (Calls, Chat),
) {
    const DOWN: &str = "the service instance is not linked";
    let _sending = outbox.sending();
    let mut wait = RETRY.0;
    loop {
        let dialled = Box::pin(dial(&identity, &name, Role::Service, &address, versions));
        match calls.refusing(DOWN, chat.unlinked(dialled)).await {
            Ok(link) => {
                tracing::info!(service.peer.name = %name, "service instance linked");
                let linked = clock.now();
                // Before `up`, so that whoever waits for it can claim.
                outbox.set_linked(link.version() >= CLAIMS);
                up.send_replace(true);
                let mut progressed = false;
                let lists = Incoming::new(access, players);
                let peers = Peers::new(lists, &mut chat, &mut calls);
                let ended = serve(link, outbox, &mut progressed, peers).await;
                calls.lost().await;
                outbox.set_linked(false);
                up.send_replace(false);
                let why = ended.err().map(|e| format!("{e:#}")).unwrap_or_default();
                tracing::warn!(
                    service.peer.name = %name,
                    exception.message = why,
                    "service instance unlinked"
                );
                // A link that fails at once, such as on a write, is not tried at once again.
                if progressed || clock.since(linked) > RETRY.1 {
                    wait = RETRY.0;
                }
            }
            Err(e) => {
                tracing::warn!(
                    service.peer.name = %name,
                    server.address = %address,
                    exception.message = %e,
                    "cannot link"
                );
            }
        }
        let pause = chat.unlinked(crate::clock::sleep(wait));
        calls.refusing(DOWN, pause).await;
        wait = (wait * 2).min(RETRY.1);
    }
}

/// Uses one link until it ends.
async fn serve(
    link: Link,
    outbox: &Outbox,
    progressed: &mut bool,
    peers: Peers<'_>,
) -> anyhow::Result<()> {
    let version = link.version();
    let (sender, mut receiver) = link.split();
    if version >= WRITES {
        return send(outbox, &sender, &mut receiver, progressed, peers).await;
    }
    tracing::warn!("the service instance is too old to take writes: they wait");
    // It has no message, so a message ends the link.
    let why = "the service instance is too old";
    peers.calls.refusing(why, receiver.recv()).await?;
    Ok(())
}
