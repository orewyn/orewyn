//! What each message of a proxy does.

use super::super::protocol::{ToGame, ToProxy};
use super::serve::Players;
use crate::model::Acted;
use crate::telemetry::context;

impl Players {
    /// Feeds one message to the kernel. It never waits, so a full send queue
    /// cannot stop the reading.
    pub(super) fn take(&mut self, message: ToGame) {
        match message {
            ToGame::Joined {
                session,
                uuid,
                connection,
                properties,
                trace,
            } => {
                let span = tracing::info_span!(
                    parent: None,
                    "player.join",
                    otel.kind = "server",
                    user.id = %uuid,
                );
                context::follow(&span, trace.as_deref());
                span.in_scope(|| self.join(session, uuid, connection, properties));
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
            ToGame::LoginAbandoned { uuid } => self.abandon(uuid),
            ToGame::Login {
                id,
                identity,
                connection,
                cookies,
                trace,
            } => {
                let span = tracing::info_span!(
                    parent: None,
                    "player.login.decide",
                    otel.kind = "server",
                );
                context::follow(&span, trace.as_deref());
                span.in_scope(|| self.login(id, &identity, connection, cookies));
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
}
