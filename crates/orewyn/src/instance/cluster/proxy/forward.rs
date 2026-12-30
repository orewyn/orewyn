//! One link of a proxy: what the edge queues goes to the game instance, and
//! what comes back goes to the player's connection.

mod outbound;
mod players;

use crate::model::{ChatMessage, ClientAction};
use crate::net::link::Version;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::mpsc;
use tokio::time::MissedTickBehavior;
use uuid::Uuid;

use self::outbound::{figures, take};
use self::players::{State, lock, queue};
use super::super::protocol::{self, ToGame, ToProxy, Voucher};
use super::front::GameEdge;
use crate::model::EdgeEvents;
use crate::net::link::{LinkError, LinkReceiver, LinkSender};

/// What the reading half may have asked of the writing one and not yet got.
const TOLD: usize = 4096;

/// How often the figures of the connections go to the game instance: once a tick.
const SAMPLE: Duration = Duration::from_millis(50);

/// Runs the link until it ends. Dropping the stays then makes each player's
/// connection move to another instance, or end.
pub(super) async fn forward(
    sender: LinkSender,
    receiver: LinkReceiver,
    mut events: EdgeEvents,
    voucher: Voucher,
    edge: &GameEdge,
) -> String {
    let state = Arc::new(Mutex::new(State::default()));
    let (tell, told) = mpsc::channel(TOLD);
    // Two halves, so that a full send queue never stops the reading.
    let ended = tokio::select! {
        ended = write(&sender, &mut events, &state, told, (&voucher, edge)) => ended,
        ended = read(receiver, &state, tell, edge) => ended,
    };
    edge.unlink();
    ended
}

/// What the reading half asks of the writing one.
enum Told {
    /// Tell the game instance that this player was dropped.
    Left(u64),
    /// Tell it that these players were taken off it.
    Drained(Vec<u64>),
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
    (voucher, edge): (&Voucher, &GameEdge),
) -> String {
    let mut sample = tokio::time::interval(SAMPLE);
    sample.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        let batch = tokio::select! {
            () = events.ready() => None,
            _ = sample.tick() => Some(figures(events, state)),
            Some(told) = told.recv() => match told {
                Told::Left(session) => Some(vec![ToGame::Left { session }]),
                Told::Drained(sessions) => Some(sessions.into_iter().map(|session| ToGame::Left { session }).collect()),
                Told::Abandoned(uuid) => Some(vec![ToGame::LoginAbandoned { uuid }]),
                Told::Cookies(names) => {
                    events.want_cookies(names);
                    continue;
                }
            },
        };
        for message in batch.unwrap_or_else(|| take(events, state, (voucher, edge))) {
            let message = for_version(message, sender.version());
            if let Err(e) = send(sender, &message).await {
                return e.to_string();
            }
        }
    }
}

/// A game instance from before signed chat reads the text of a message alone.
fn for_version(mut message: ToGame, version: Version) -> ToGame {
    if let ToGame::Acted { action, .. } = &mut message
        && let ClientAction::Chat(said) = action
        && version < protocol::SIGNED_CHAT
    {
        *said = ChatMessage::plain(std::mem::take(&mut said.text));
    }
    message
}

/// Takes in what the game instance says of itself.
fn describe(edge: &GameEdge, message: ToProxy) -> anyhow::Result<()> {
    match message {
        ToProxy::Added { registry, entries } => edge.added(registry, entries),
        ToProxy::World(view) => edge.view(view),
        _ => Ok(()),
    }
}

/// Reads what the game instance sends.
async fn read(
    mut receiver: LinkReceiver,
    state: &Mutex<State>,
    tell: mpsc::Sender<Told>,
    edge: &GameEdge,
) -> String {
    loop {
        let bytes = match receiver.recv().await {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return "it closed the link".to_owned(),
            Err(e) => return e.to_string(),
        };
        let message = match protocol::decode(&bytes) {
            Ok(message) => message,
            Err(e) => return e.to_string(),
        };
        if let Err(why) = take_in(message, bytes.len(), state, &tell, edge).await {
            return why;
        }
    }
}

/// Acts on one message of `length` bytes; an error says why the link ends.
async fn take_in(
    message: ToProxy,
    length: usize,
    state: &Mutex<State>,
    tell: &mpsc::Sender<Told>,
    edge: &GameEdge,
) -> Result<(), String> {
    match message {
        ToProxy::Command { session, command } => {
            let kept = queue(&mut lock(state), session, command, length);
            if !kept && tell.try_send(Told::Left(session)).is_err() {
                return Err("too many slow players at once".to_owned());
            }
        }
        ToProxy::Closed { session } => lock(state).end(session),
        ToProxy::Login { id, uuid, decision } => {
            let allowed = decision.allows();
            let taken = lock(state).answered(id, uuid, decision);
            // Nobody will join, so the game instance takes the place back.
            if allowed && !taken && tell.try_send(Told::Abandoned(uuid)).is_err() {
                return Err("too many late logins at once".to_owned());
            }
        }
        ToProxy::Status { id, decision } => {
            let reply = lock(state).statuses.remove(&id);
            if let Some(reply) = reply {
                let _ = reply.send(decision);
            }
        }
        ToProxy::Cookies(names) => {
            // A full queue drops this list; the next change sends one again.
            let _ = tell.try_send(Told::Cookies(names));
        }
        message @ (ToProxy::Added { .. } | ToProxy::World(_)) => {
            if let Err(e) = describe(edge, message) {
                return Err(format!("{e:#}"));
            }
        }
        // Applied at once, so it is there for the commands queued after it.
        ToProxy::Player(card) => edge.introduce(card),
        ToProxy::PlayerGone { uuid, stay } => edge.forget(uuid, stay),
        ToProxy::Listed(player) => edge.list(player),
        ToProxy::Unlisted { uuid } => edge.unlist(uuid),
        ToProxy::Draining => {
            // The edge goes first, so that the players see the instance as gone.
            edge.drain();
            let sessions = lock(state).end_all();
            if tell.send(Told::Drained(sessions)).await.is_err() {
                return Err("the writing half ended".to_owned());
            }
        }
    }
    Ok(())
}

/// Queues one message. A message that cannot be written or is too long is
/// logged and left out; an error means that the link is gone.
async fn send(sender: &LinkSender, message: &ToGame) -> Result<(), LinkError> {
    let bytes = match protocol::encode(message) {
        Ok(bytes) => bytes,
        Err(e) => {
            tracing::error!(exception.message = %e, "a message to the game instance was left out");
            return Ok(());
        }
    };
    match sender.send(bytes).await {
        Err(e @ LinkError::BadMessageLength { .. }) => {
            tracing::error!(exception.message = %e, "a message to the game instance was left out");
            Ok(())
        }
        other => other,
    }
}
