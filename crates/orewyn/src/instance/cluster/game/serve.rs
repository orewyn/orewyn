//! One link of a game instance: what the proxy sends goes into the kernel's
//! queues as if the edge ran here, and what the kernel answers goes back.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::Semaphore;
use tokio::task::{AbortHandle, JoinSet};
use uuid::Uuid;

use super::super::PlayerHolds;
use super::super::protocol::{self, Gate, PlayerIdentity, ToGame, ToProxy, ViewSource};
use super::Kernel;
use super::drain::Leaving;
use super::listing;
use super::owners::Owners;
use super::send::send;
use crate::model::access::Access;
use crate::model::{Acted, EdgeLink};
use crate::net::link::{LinkReceiver, LinkSender, Peer};

/// Logins and status requests that wait for the kernel at once, for each link.
const WAITING_REQUESTS: usize = 256;

/// How often the cookies that plugins want and the view of the worlds are looked at.
const CHECK: Duration = Duration::from_secs(1);

/// One stay of one player on this link.
pub(super) struct Stay {
    pub(super) uuid: Uuid,
    /// Its name among the stays of every link.
    pub(super) owner: u64,
    /// The task that sends the player's commands.
    pub(super) task: AbortHandle,
}

/// The players of one link.
pub(super) struct Players {
    pub(super) edge: EdgeLink,
    pub(super) access: Arc<Access>,
    pub(super) holds: Option<PlayerHolds>,
    pub(super) owners: Owners,
    /// The number of this link among all.
    pub(super) link: u64,
    /// The proxy, whose key its identities are signed with.
    pub(super) proxy: Peer,
    pub(super) gate: Gate,
    pub(super) leaving: Leaving,
    /// Whether a refused identity has been warned of.
    pub(super) warned: bool,
    pub(super) sender: LinkSender,
    /// By the proxy's session number.
    pub(super) stays: BTreeMap<u64, Stay>,
    /// One task for each stay; it ends when the kernel lets go of the player.
    pub(super) commands: JoinSet<u64>,
    requests: JoinSet<()>,
    waiting: Arc<Semaphore>,
    /// Logins that the kernel accepted and that have not joined: each holds a
    /// place until it joins or is abandoned. Only these may join.
    pub(super) accepted: Arc<Mutex<Accepted>>,
}

/// The signed identities of the accepted logins of each player, oldest first.
pub(super) type Accepted = BTreeMap<Uuid, Vec<PlayerIdentity>>;

/// Serves the link until it ends; every player of it then leaves.
pub(super) async fn serve(
    proxy: Peer,
    sender: LinkSender,
    mut receiver: LinkReceiver,
    Kernel {
        edge,
        access,
        players: holds,
        owners,
        gate,
        view,
        drain,
    }: Kernel,
) -> Result<(), String> {
    let mut players = Players {
        edge,
        access,
        holds,
        link: owners.number(),
        owners,
        proxy,
        gate,
        leaving: drain.link(),
        warned: false,
        sender,
        stays: BTreeMap::new(),
        commands: JoinSet::new(),
        requests: JoinSet::new(),
        waiting: Arc::new(Semaphore::new(WAITING_REQUESTS)),
        accepted: Arc::default(),
    };
    let (list, owners, sender) = (
        players.edge.listed_players(),
        players.owners.clone(),
        players.sender.clone(),
    );
    let ended = tokio::select! {
        ended = players.run(&mut receiver, &view) => ended,
        () = listing::publish(list, owners, sender) => Ok(()),
    };
    players.end().await;
    ended
}

impl Players {
    async fn run(&mut self, receiver: &mut LinkReceiver, view: &ViewSource) -> Result<(), String> {
        let mut cookies: Arc<[String]> = Arc::from([]);
        // The first tick is at once: the proxy takes no player before the view.
        let mut shown = None;
        let mut look = tokio::time::interval(CHECK);
        loop {
            self.leaving.settle(self.stays.is_empty());
            tokio::select! {
                message = receiver.recv() => {
                    let Some(bytes) = message.map_err(|e| e.to_string())? else {
                        return Ok(());
                    };
                    self.take(protocol::decode(&bytes).map_err(|e| e.to_string())?);
                }
                Some(done) = self.commands.join_next() => {
                    // An aborted task has no stay left to forget.
                    if let Some(stay) = done.ok().and_then(|session| self.stays.remove(&session)) {
                        self.owners.release(stay.uuid, stay.owner);
                    }
                }
                Some(_) = self.requests.join_next() => {}
                () = self.leaving.due() => self.leaving.ask(&self.sender).await,
                _ = look.tick() => {
                    let now = view.now();
                    // A view that found no room is tried again.
                    if shown.as_ref() != Some(&now) && self.answer(ToProxy::World(now.clone())) {
                        shown = Some(now);
                    }
                    let wanted = self.edge.wanted_cookies();
                    // A list that found no room is tried again.
                    if wanted != cookies && self.answer(ToProxy::Cookies(wanted.to_vec())) {
                        cookies = wanted;
                    }
                }
            }
        }
    }

    /// The link is over: its players leave, and its logins give up their places.
    async fn end(&mut self) {
        for stay in std::mem::take(&mut self.stays).into_values() {
            self.leave(&stay);
        }
        // A login still with the kernel may yet be accepted, so wait for it.
        while self.requests.join_next().await.is_some() {}
        let accepted = std::mem::take(&mut *lock(&self.accepted));
        for identity in accepted.into_values().flatten() {
            self.edge.login_abandoned(identity.profile.uuid);
        }
    }

    pub(super) fn leave(&self, stay: &Stay) {
        stay.task.abort();
        if self.owners.release(stay.uuid, stay.owner) {
            self.edge.left(stay.uuid);
        }
    }

    /// The player of a session that still speaks for them.
    fn player(&self, session: u64) -> Option<Uuid> {
        let stay = self.stays.get(&session)?;
        self.owners.owns(stay.uuid, stay.owner).then_some(stay.uuid)
    }

    /// Feeds one message to the kernel. It never waits, so a full send queue
    /// cannot stop the reading.
    fn take(&mut self, message: ToGame) {
        match message {
            ToGame::Joined {
                session,
                uuid,
                connection,
                properties,
            } => self.join(session, uuid, connection, properties),
            ToGame::Left { session } => {
                if let Some(stay) = self.stays.remove(&session) {
                    self.leave(&stay);
                }
            }
            ToGame::Client { session, change } => {
                if let Some(uuid) = self.player(session) {
                    self.edge.client(uuid, change);
                }
            }
            ToGame::Acted { session, action } => {
                // `new` refuses the numbers that the edge would not have let in.
                if let Some(acted) = self.player(session).and_then(|u| Acted::new(u, action)) {
                    self.edge.acted(acted);
                }
            }
            ToGame::LoginAbandoned { uuid } => self.abandon(uuid),
            ToGame::Login {
                id,
                identity,
                connection,
                cookies,
            } => self.login(id, &identity, connection, cookies),
            ToGame::Status { id, request } => {
                let edge = self.edge.clone();
                self.request(async move {
                    let decision = edge.status(request).await;
                    ToProxy::Status { id, decision }
                });
            }
        }
    }

    /// Waits for an answer in a task of its own. With too many waiting, the
    /// request is dropped, `false`, and the proxy's own wait ends it.
    pub(super) fn request(
        &mut self,
        answer: impl Future<Output = ToProxy> + Send + 'static,
    ) -> bool {
        let Ok(place) = Arc::clone(&self.waiting).try_acquire_owned() else {
            tracing::warn!("too many requests wait for the kernel; one was dropped");
            return false;
        };
        let sender = self.sender.clone();
        self.requests.spawn(async move {
            let message = answer.await;
            // A link that is gone ends the reading too.
            let _ = send(&sender, &message).await;
            drop(place);
        });
        true
    }

    pub(super) fn answer(&mut self, message: ToProxy) -> bool {
        self.request(std::future::ready(message))
    }
}

pub(super) fn lock(accepted: &Mutex<Accepted>) -> std::sync::MutexGuard<'_, Accepted> {
    accepted.lock().unwrap_or_else(PoisonError::into_inner)
}
