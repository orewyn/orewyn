//! The figures of the connections: taken once a tick, and one event for each player
//! however many samples a proxy sent
//! ([ADR-0485](../../../../docs/adr/ADR-0485-connection-health.md)).

use std::collections::BTreeMap;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::health::ConnectionHealth;
use crate::model::{Acted, ClientAction, Movement};

/// The samples of one tick, by player.
pub(super) type Figures = BTreeMap<EntityId, ConnectionHealth>;

impl State {
    /// The figures of the connections, while a plugin watches them.
    pub(super) fn connection_figures(&mut self) -> Vec<Acted> {
        let watched = self.watched("orewyn:player/connection");
        let was = std::mem::replace(&mut self.actions.metering, watched);
        if !watched {
            return Vec::new();
        }
        let figures = self.events.take_health();
        // What piled up while nobody watched is no figure of one tick.
        if was { figures } else { Vec::new() }
    }

    pub(super) fn queue_figures(
        &mut self,
        figures: Figures,
        last: &mut BTreeMap<EntityId, Movement>,
    ) {
        if figures.is_empty() || !self.watched("orewyn:player/connection") {
            return;
        }
        // Figures are no packet, so they arrived at no moment.
        self.actions.arrival = None;
        for (player, health) in figures {
            self.queue_watched(player, ClientAction::Connection(health), last);
        }
    }
}
