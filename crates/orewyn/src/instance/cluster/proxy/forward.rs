//! One link of a proxy: what the edge queues goes to the game instance, and
//! what comes back goes to the player's connection.

mod players;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use tokio::sync::{Semaphore, mpsc};
use uuid::Uuid;

use self::players::{PLAYER_BUDGET, PLAYER_COMMANDS, State, Stay, hand, lock, queue};
use super::super::protocol::{self, GameView, PlayerIdentity, ToGame, ToProxy, Voucher};
use crate::model::{Acted, EdgeEvent, EdgeEvents, LoginDecision, LoginRequest};
use crate::net::link::{LinkError, LinkReceiver, LinkSender};

/// What the reading half may have asked of the writing one and not yet got.
const TOLD: usize = 4096;

/// Runs the link until it ends. Dropping the stays then ends every player's
/// connection.
pub(super) async fn forward(
    sender: LinkSender,
    receiver: LinkReceiver,
    mut events: EdgeEvents,
    voucher: Voucher,
    on_view: impl FnMut(GameView) -> anyhow::Result<()> + Send,
) -> String {
    let state = Arc::new(Mutex::new(State::default()));
    let (tell, told) = mpsc::channel(TOLD);
    // Two halves, so that a full send queue never stops the reading.
    tokio::select! {
        ended = write(&sender, &mut events, &state, told, &voucher) => ended,
        ended = read(receiver, &state, tell, on_view) => ended,
    }
}

/// What the reading half asks of the writing one.
enum Told {
    /// Tell the game instance that this player was dropped.
    Left(u64),
    /// This login was accepted after the edge stopped waiting.
    Abandoned(Uuid),
    /// Ask clients for these cookies.
    Cookies(Vec<String>),
}

/// Sends what the edge queued.
async fn write(
    sender: &LinkSender,
    events: &mut EdgeEvents,
    state: &Mutex<State>,
    mut told: mpsc::Receiver<Told>,
    voucher: &Voucher,
) -> String {
    loop {
        let batch = tokio::select! {
            () = events.ready() => None,
            Some(told) = told.recv() => match told {
                Told::Left(session) => Some(vec![ToGame::Left { session }]),
                Told::Abandoned(uuid) => Some(vec![ToGame::LoginAbandoned { uuid }]),
                Told::Cookies(names) => {
                    events.want_cookies(names);
                    continue;
                }
            },
        };
        for message in batch.unwrap_or_else(|| take(events, state, voucher)) {
            if let Err(e) = send(sender, &message).await {
                return e.to_string();
            }
        }
    }
}

/// The queued events as messages: logins, then who came and went, then what
/// they did. The actions are drained first, so that the join of each one is in
/// this batch or an earlier one.
fn take(events: &EdgeEvents, state: &Mutex<State>, voucher: &Voucher) -> Vec<ToGame> {
    let actions = events.drain_actions();
    let presence = events.drain_presence();
    let mut out = Vec::new();
    let mut state = lock(state);
    for login in events.drain_login(usize::MAX) {
        let LoginRequest {
            profile,
            connection,
            cookies,
        } = login.request;
        let identity = PlayerIdentity {
            profile,
            remote_ip: connection.remote_ip,
        };
        let identity = match voucher.sign(&identity) {
            Ok(identity) => identity,
            // Dropping the reply refuses the login.
            Err(e) => {
                tracing::error!("cannot sign a player's identity: {e}");
                continue;
            }
        };
        let id = state.number();
        state.logins.insert(id, login.reply);
        out.push(ToGame::Login {
            id,
            identity,
            connection,
            cookies,
        });
    }
    for status in events.drain_status(usize::MAX) {
        let id = state.number();
        state.statuses.insert(id, status.reply);
        let request = status.request;
        out.push(ToGame::Status { id, request });
    }
    // An edge that stopped waiting leaves a closed answer behind.
    state.logins.retain(|_, reply| !reply.is_closed());
    state.statuses.retain(|_, reply| !reply.is_closed());
    out.extend(presence.into_iter().filter_map(|e| came(&mut state, e)));
    out.extend(actions.into_iter().filter_map(|a| did(&state, a)));
    out
}

fn came(state: &mut State, event: EdgeEvent) -> Option<ToGame> {
    match event {
        EdgeEvent::Joined {
            profile,
            connection,
            commands,
            ..
        } => {
            let session = state.number();
            let (to_edge, queued) = mpsc::channel(PLAYER_COMMANDS);
            let task = state.handing.spawn(hand(queued, commands));
            while state.handing.try_join_next().is_some() {}
            let stay = Stay {
                uuid: profile.uuid,
                to_edge,
                budget: Arc::new(Semaphore::new(PLAYER_BUDGET)),
                task,
                loaded: BTreeMap::new(),
            };
            state.stays.insert(session, stay);
            state.players.insert(profile.uuid, session);
            Some(ToGame::Joined {
                session,
                uuid: profile.uuid,
                connection,
            })
        }
        EdgeEvent::Left { uuid } => {
            let session = state.players.get(&uuid).copied()?;
            state.end(session);
            Some(ToGame::Left { session })
        }
        EdgeEvent::LoginAbandoned { uuid } => Some(ToGame::LoginAbandoned { uuid }),
        EdgeEvent::Client { uuid, change } => {
            let session = *state.players.get(&uuid)?;
            Some(ToGame::Client { session, change })
        }
        // The console, management, HTTP and host replies are the game
        // instance's own: an edge does not raise them.
        _ => None,
    }
}

fn did(state: &State, acted: Acted) -> Option<ToGame> {
    Some(ToGame::Acted {
        session: *state.players.get(&acted.uuid)?,
        action: acted.action,
    })
}

/// Reads what the game instance sends.
async fn read(
    mut receiver: LinkReceiver,
    state: &Mutex<State>,
    tell: mpsc::Sender<Told>,
    mut on_view: impl FnMut(GameView) -> anyhow::Result<()> + Send,
) -> String {
    loop {
        let bytes = match receiver.recv().await {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return "it closed the link".to_owned(),
            Err(e) => return e.to_string(),
        };
        match protocol::decode(&bytes) {
            Ok(ToProxy::Command { session, command }) => {
                let kept = queue(&mut lock(state), session, command, bytes.len());
                if !kept && tell.try_send(Told::Left(session)).is_err() {
                    return "too many slow players at once".to_owned();
                }
            }
            Ok(ToProxy::Closed { session }) => lock(state).end(session),
            Ok(ToProxy::Login { id, uuid, decision }) => {
                let reply = lock(state).logins.remove(&id);
                let allowed = decision == LoginDecision::Allow;
                let taken = reply.is_some_and(|reply| reply.send(decision).is_ok());
                // Nobody will join, so the game instance takes the place back.
                if allowed && !taken && tell.try_send(Told::Abandoned(uuid)).is_err() {
                    return "too many late logins at once".to_owned();
                }
            }
            Ok(ToProxy::Status { id, decision }) => {
                let reply = lock(state).statuses.remove(&id);
                if let Some(reply) = reply {
                    let _ = reply.send(decision);
                }
            }
            Ok(ToProxy::Cookies(names)) => {
                // A full queue drops this list; the next change sends one again.
                let _ = tell.try_send(Told::Cookies(names));
            }
            Ok(ToProxy::World(view)) => {
                if let Err(e) = on_view(view) {
                    return format!("{e:#}");
                }
            }
            Err(e) => return e.to_string(),
        }
    }
}

/// Queues one message. A message that cannot be written or is too long is
/// logged and left out; an error means that the link is gone.
async fn send(sender: &LinkSender, message: &ToGame) -> Result<(), LinkError> {
    let bytes = match protocol::encode(message) {
        Ok(bytes) => bytes,
        Err(e) => {
            tracing::error!("a message to the game instance was left out: {e}");
            return Ok(());
        }
    };
    match sender.send(bytes).await {
        Err(e @ LinkError::BadMessageLength { .. }) => {
            tracing::error!("a message to the game instance was left out: {e}");
            Ok(())
        }
        other => other,
    }
}
