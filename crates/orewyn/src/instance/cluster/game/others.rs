//! Tells a proxy of the players of other proxies, in the stream of the player
//! who is shown them, so that each card arrives before what needs it
//! ([ADR-0402](../../../../../docs/adr/ADR-0402-players-of-other-proxies.md)).

use std::collections::BTreeMap;

use uuid::Uuid;

use super::super::protocol::ToProxy;
use super::owners::Owners;
use crate::model::Tracked;
use crate::model::{EntityLook, PlayerCommand};

/// What one player's stream has said about others.
pub(super) struct Introductions {
    owners: Owners,
    link: u64,
    /// The stay of each player that was sent.
    // ponytail: one who left while this player could not see them stays on the
    // proxy until the link ends; a notice to every link would end that.
    told: BTreeMap<Uuid, u64>,
}

impl Introductions {
    pub(super) const fn new(owners: Owners, link: u64) -> Self {
        let told = BTreeMap::new();
        Self { owners, link, told }
    }

    /// The cards that the proxy needs before it reads `command`.
    pub(super) fn before(&mut self, command: &PlayerCommand) -> Vec<ToProxy> {
        let mut cards = Vec::new();
        for change in changes(command) {
            let uuid = match change {
                Tracked::List(entry) => entry.uuid,
                Tracked::Spawn(spawn) if matches!(spawn.look, EntityLook::Player(_)) => spawn.uuid,
                _ => continue,
            };
            let Some(card) = self.owners.elsewhere(self.link, uuid) else {
                continue;
            };
            if self.told.insert(uuid, card.stay) != Some(card.stay) {
                cards.push(ToProxy::Player(card));
            }
        }
        cards
    }

    /// What the proxy can forget once it has read `command`: those who left.
    pub(super) fn after(&mut self, command: &PlayerCommand) -> Vec<ToProxy> {
        let mut gone = Vec::new();
        for change in changes(command) {
            let Tracked::Unlist(uuid) = *change else {
                continue;
            };
            if !self.owners.holds(uuid)
                && let Some(stay) = self.told.remove(&uuid)
            {
                gone.push(ToProxy::PlayerGone { uuid, stay });
            }
        }
        gone
    }
}

fn changes(command: &PlayerCommand) -> &[Tracked] {
    match command {
        PlayerCommand::Others(changes) => changes,
        _ => &[],
    }
}
