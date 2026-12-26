//! Sends a proxy the game instance's player list, so that players on its other game
//! instances see them ([ADR-0470](../../../../../docs/adr/ADR-0470-one-player-list-for-a-proxy.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use tokio::sync::watch;
use uuid::Uuid;

use super::super::protocol::{self, ToProxy};
use super::owners::Owners;
use super::send::send;
use crate::model::{ListedPlayer, TabListing};
use crate::net::link::LinkSender;

/// Sends each change of the list, in order, until the link is gone.
pub(super) async fn publish(
    mut list: watch::Receiver<Arc<[TabListing]>>,
    owners: Owners,
    sender: LinkSender,
) {
    let mut sent = BTreeMap::new();
    if sender.version() >= protocol::PLAYER_LIST {
        list.mark_changed();
        while list.changed().await.is_ok() {
            let now = list.borrow_and_update().clone();
            for message in changes(&mut sent, &now, &owners) {
                if send(&sender, &message).await.is_err() {
                    return std::future::pending().await;
                }
            }
        }
    }
    // The reading half ends the link; this never does.
    std::future::pending::<()>().await;
}

/// What the proxy has to hear to know `now`, after it heard `sent`.
fn changes(
    sent: &mut BTreeMap<Uuid, ListedPlayer>,
    now: &[TabListing],
    owners: &Owners,
) -> Vec<ToProxy> {
    let now: BTreeMap<Uuid, ListedPlayer> = now
        .iter()
        .filter_map(|entry| {
            // A player that no link holds any more has left.
            let card = owners.card(entry.uuid)?;
            let player = ListedPlayer {
                entry: entry.clone(),
                name: card.name,
                properties: card
                    .properties
                    .into_iter()
                    .map(|p| (p.name, p.value, p.signature))
                    .collect(),
            };
            Some((entry.uuid, player))
        })
        .collect();
    let gone = sent.keys().filter(|uuid| !now.contains_key(uuid));
    let gone = gone.map(|&uuid| ToProxy::Unlisted { uuid });
    let new = now.iter().filter(|(uuid, p)| sent.get(uuid) != Some(p));
    let new = new.map(|(_, p)| ToProxy::Listed(p.clone()));
    let messages = gone.chain(new).collect();
    *sent = now;
    messages
}
