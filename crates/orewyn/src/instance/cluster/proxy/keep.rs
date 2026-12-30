//! Keeping one game instance linked.

use crate::clock::{self, Clock};
use std::collections::BTreeSet;
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use tokio::sync::watch;

use super::front::Front;
use super::{Channels, forward};
use crate::instance::cluster::dial;
use crate::instance::cluster::protocol::Voucher;
use crate::model::{EdgeLink, edge_channel};
use crate::net::link::{Identity, InstanceName, Role, Versions};
use crate::telemetry::Instruments;

/// The first and the longest wait before a game instance is dialled again.
const RETRY: (Duration, Duration) = (Duration::from_millis(200), Duration::from_secs(10));

/// How long a status request waits for the game instance.
const STATUS_WAIT: Duration = Duration::from_secs(2);

/// A game instance of the config.
pub(super) struct Game {
    pub(super) name: InstanceName,
    pub(super) address: String,
    pub(super) front: Arc<Front>,
    pub(super) instruments: Instruments,
    pub(super) clock: Arc<dyn Clock>,
}

/// Keeps one game instance linked, for as long as the proxy runs.
pub(super) async fn keep(
    (identity, versions): (Identity, Versions),
    game: Game,
    linked: watch::Sender<BTreeSet<String>>,
    channels: Channels,
) {
    let Game {
        name,
        address,
        front,
        instruments,
        clock,
    } = game;
    let mut wait = RETRY.0;
    // The receivers are gone only when the proxy is.
    while !linked.is_closed() {
        match dial(&identity, &name, Role::Game, &address, versions).await {
            Ok(link) => {
                wait = RETRY.0;
                tracing::info!(service.peer.name = %name, "game instance linked");
                let (sender, receiver) = link.split();
                let (edge, events) = edge_channel(4096, 256, STATUS_WAIT);
                let edge = edge.measured(instruments.clone());
                let set = |edge: Option<EdgeLink>| {
                    let mut channels = channels.lock().unwrap_or_else(PoisonError::into_inner);
                    match edge {
                        Some(edge) => channels.insert(name.to_string(), edge),
                        None => channels.remove(name.as_str()),
                    };
                };
                let players = front.game(name.as_str(), edge.clone(), linked.clone());
                set(Some(edge));
                let voucher =
                    Voucher::new(identity.signer().clone(), name.clone(), Arc::clone(&clock));
                // The block owns the edge, which leaves with the link.
                let ended = async move {
                    forward::forward(sender, receiver, events, voucher, &players).await
                }
                .await;
                set(None);
                linked.send_modify(|linked| {
                    linked.remove(name.as_str());
                });
                tracing::warn!(
                    service.peer.name = %name,
                    exception.message = %ended,
                    "game instance unlinked"
                );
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
        clock::sleep(wait).await;
        wait = (wait * 2).min(RETRY.1);
    }
}
