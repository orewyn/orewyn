//! What the edge queued, as the messages that go to the game instance.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use tokio::sync::{Semaphore, mpsc};

use super::super::super::protocol::{PlayerIdentity, ToGame, Voucher};
use super::super::front::GameEdge;
use super::players::{Login, PLAYER_BUDGET, PLAYER_COMMANDS, State, Stay, hand, lock};
use crate::model::{Acted, EdgeEvent, EdgeEvents, LoginRequest};

/// The queued events as messages: logins, then who came and went, then what
/// they did. The actions are drained first, so that the join of each one is in
/// this batch or an earlier one.
pub(super) fn take(
    events: &EdgeEvents,
    state: &Mutex<State>,
    (voucher, edge): (&Voucher, &GameEdge),
) -> Vec<ToGame> {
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
                tracing::error!(exception.message = %e, "cannot sign a player's identity");
                continue;
            }
        };
        let id = state.number();
        let trace = login.trace;
        let waiting = Login {
            reply: login.reply,
            trace: trace.clone(),
        };
        state.logins.insert(id, waiting);
        out.push(ToGame::Login {
            id,
            identity,
            connection,
            cookies,
            trace,
        });
    }
    for status in events.drain_status(usize::MAX) {
        let id = state.number();
        state.statuses.insert(id, status.reply);
        let request = status.request;
        out.push(ToGame::Status { id, request });
    }
    // An edge that stopped waiting leaves a closed answer behind.
    state.logins.retain(|_, login| !login.reply.is_closed());
    state.statuses.retain(|_, reply| !reply.is_closed());
    out.extend(
        presence
            .into_iter()
            .filter_map(|e| came(&mut state, e, edge)),
    );
    out.extend(actions.into_iter().filter_map(|a| did(&state, a)));
    out
}

/// The figures of the connections, which the game instance adds up by tick.
/// `ponytail:` sent whether or not a plugin there watches them; upgrade path: the game
/// instance says so over the link.
pub(super) fn figures(events: &EdgeEvents, state: &Mutex<State>) -> Vec<ToGame> {
    let figures = events.take_health();
    let state = lock(state);
    figures.into_iter().filter_map(|a| did(&state, a)).collect()
}

fn came(state: &mut State, event: EdgeEvent, edge: &GameEdge) -> Option<ToGame> {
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
                properties: edge.properties(profile.uuid),
                trace: state.traces.remove(&profile.uuid),
            })
        }
        EdgeEvent::Left { uuid } => {
            let session = state.players.get(&uuid).copied()?;
            state.end(session);
            Some(ToGame::Left { session })
        }
        EdgeEvent::LoginAbandoned { uuid } => {
            state.traces.remove(&uuid);
            Some(ToGame::LoginAbandoned { uuid })
        }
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
