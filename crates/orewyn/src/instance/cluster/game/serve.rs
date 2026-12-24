//! One link of a game instance: what the proxy sends goes into the kernel's
//! queues as if the edge ran here, and what the kernel answers goes back.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::Semaphore;
use tokio::task::{AbortHandle, JoinSet};
use uuid::Uuid;

use super::super::protocol::{self, ToGame, ToProxy};
use super::owners::Owners;
use super::send::{send, send_commands};
use crate::model::access::Access;
use crate::model::{Acted, EdgeLink, LoginDecision};
use crate::net::link::{LinkReceiver, LinkSender};

/// Logins and status requests that wait for the kernel at once, for each link.
const WAITING_REQUESTS: usize = 256;

/// How often the cookies that plugins want are looked at.
const COOKIE_CHECK: Duration = Duration::from_secs(1);

/// One stay of one player on this link.
struct Stay {
    uuid: Uuid,
    /// Its name among the stays of every link.
    owner: u64,
    /// The task that sends the player's commands.
    task: AbortHandle,
}

/// The players of one link.
struct Players {
    edge: EdgeLink,
    access: Arc<Access>,
    owners: Owners,
    sender: LinkSender,
    /// By the proxy's session number.
    stays: BTreeMap<u64, Stay>,
    /// One task for each stay; it ends when the kernel lets go of the player.
    commands: JoinSet<u64>,
    requests: JoinSet<()>,
    waiting: Arc<Semaphore>,
    /// Logins that the kernel accepted and that have not joined: each holds a
    /// place until it joins or is abandoned.
    accepted: Arc<Mutex<BTreeSet<Uuid>>>,
}

/// Serves the link until it ends; every player of it then leaves.
pub(super) async fn serve(
    sender: LinkSender,
    mut receiver: LinkReceiver,
    (edge, access, owners): (EdgeLink, Arc<Access>, Owners),
) -> Result<(), String> {
    let mut players = Players {
        edge,
        access,
        owners,
        sender,
        stays: BTreeMap::new(),
        commands: JoinSet::new(),
        requests: JoinSet::new(),
        waiting: Arc::new(Semaphore::new(WAITING_REQUESTS)),
        accepted: Arc::default(),
    };
    let ended = players.run(&mut receiver).await;
    players.end().await;
    ended
}

impl Players {
    async fn run(&mut self, receiver: &mut LinkReceiver) -> Result<(), String> {
        let mut cookies: Arc<[String]> = Arc::from([]);
        let mut look = tokio::time::interval(COOKIE_CHECK);
        loop {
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
                _ = look.tick() => {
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
        for uuid in accepted {
            self.edge.login_abandoned(uuid);
        }
    }

    fn leave(&self, stay: &Stay) {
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
                profile,
                mut connection,
            } => {
                // The operators of this instance, not what the proxy says.
                connection.operator = self.access.level(profile.uuid);
                let uuid = profile.uuid;
                lock(&self.accepted).remove(&uuid);
                let owner = self.owners.claim(uuid);
                let commands = self.edge.joined(profile, connection);
                let task =
                    self.commands
                        .spawn(send_commands(session, commands, self.sender.clone()));
                if let Some(old) = self.stays.insert(session, Stay { uuid, owner, task }) {
                    self.leave(&old);
                }
            }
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
            ToGame::LoginAbandoned { uuid } => {
                lock(&self.accepted).remove(&uuid);
                self.edge.login_abandoned(uuid);
            }
            ToGame::Login { id, request } => {
                let edge = self.edge.clone();
                let accepted = Arc::clone(&self.accepted);
                self.request(async move {
                    let uuid = request.profile.uuid;
                    let decision = edge.login(request).await;
                    if decision == LoginDecision::Allow {
                        lock(&accepted).insert(uuid);
                    }
                    ToProxy::Login { id, uuid, decision }
                });
            }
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
    fn request(&mut self, answer: impl Future<Output = ToProxy> + Send + 'static) -> bool {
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

    fn answer(&mut self, message: ToProxy) -> bool {
        self.request(std::future::ready(message))
    }
}

fn lock(accepted: &Mutex<BTreeSet<Uuid>>) -> std::sync::MutexGuard<'_, BTreeSet<Uuid>> {
    accepted.lock().unwrap_or_else(PoisonError::into_inner)
}
