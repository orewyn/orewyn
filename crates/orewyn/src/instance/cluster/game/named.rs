//! Who may play on a link: a login needs an identity that is signed for this
//! instance and new, and a join needs such a login that the kernel accepted.

use std::sync::Arc;

use tokio::sync::mpsc;
use tracing::Instrument as _;
use uuid::Uuid;

use super::super::protocol::{PlayerCard, PlayerIdentity, ToProxy};
use super::enter::Entry;
use super::others::Introductions;
use super::send::send_commands;
use super::serve::{Accepted, Players, Stay, lock};
use crate::model::access::Refusal;
use crate::model::{ConnectionInfo, LoginDecision, LoginRequest, Text};
use crate::net::auth::session::ProfileProperty;

impl Players {
    /// The identity in `token`, or `None` if it is not to be believed.
    fn open(&mut self, token: &[u8]) -> Option<PlayerIdentity> {
        let refused = match self.gate.open(&self.proxy, token) {
            Ok(identity) => return Some(identity),
            Err(e) => e,
        };
        // Once a link: a proxy can cause this as often as it likes.
        let proxy = &self.proxy.name;
        if std::mem::replace(&mut self.warned, true) {
            tracing::debug!(
                service.peer.name = %proxy,
                exception.message = %refused,
                "a player's identity is refused"
            );
        } else {
            tracing::warn!(
                service.peer.name = %proxy,
                exception.message = %refused,
                "a player's identity is refused"
            );
        }
        None
    }

    /// The newest connection of a player is the one that joins.
    pub(super) fn join(
        &mut self,
        session: u64,
        uuid: Uuid,
        mut connection: ConnectionInfo,
        properties: Vec<ProfileProperty>,
    ) {
        // One who was on the way while the drain began goes where the others go.
        if self.leaving.started() {
            self.abandon(uuid);
            // Before the proxy knows of the drain, `Closed` would disconnect the
            // player. It then takes them off with the others, or when the link ends.
            if self.leaving.asked() {
                self.answer(ToProxy::Closed { session });
            }
            return;
        }
        let identity = take(&mut lock(&self.accepted), uuid, Vec::pop);
        let Some(PlayerIdentity { profile, remote_ip }) = identity else {
            tracing::debug!(user.id = %uuid, "a join without an accepted login");
            self.answer(ToProxy::Closed { session });
            return;
        };
        connection.remote_ip = remote_ip;
        // The operators of this instance, not what the proxy says.
        connection.operator = self.access.level(uuid);
        let card = PlayerCard {
            stay: 0,
            uuid,
            name: profile.name.clone(),
            properties,
            skin_parts: connection.client.skin_parts,
        };
        let (owner, replaced) = self.owners.claim(self.link, card);
        let others = Introductions::new(self.owners.clone(), self.link);
        let sender = self.sender.clone();
        let task = match self.holds.clone() {
            None => {
                // Not after a newer join from another link, which the kernel
                // would then take for the older one.
                let commands = self
                    .owners
                    .while_owner(uuid, owner, || self.edge.joined(profile, connection))
                    .unwrap_or_else(|| mpsc::channel(1).1);
                self.commands
                    .spawn(send_commands(session, commands, sender, others, replaced))
            }
            Some(holds) => {
                let entry = Entry {
                    edge: self.edge.clone(),
                    profile,
                    connection,
                    owners: self.owners.clone(),
                    owner,
                    replaced: replaced.clone(),
                };
                // The span of the join ends when the player is in: it does
                // not last as long as the connection.
                let span = tracing::Span::current();
                self.commands.spawn(async move {
                    match entry.enter(&holds, session, &sender).instrument(span).await {
                        Some(commands) => {
                            send_commands(session, commands, sender, others, replaced).await
                        }
                        None => session,
                    }
                })
            }
        };
        if let Some(old) = self.stays.insert(session, Stay { uuid, owner, task }) {
            self.leave(&old);
        }
    }

    /// The oldest connection of a player is the one that ends before play.
    pub(super) fn abandon(&mut self, uuid: Uuid) {
        let oldest = |logins: &mut Vec<_>| (!logins.is_empty()).then(|| logins.remove(0));
        // A login that was never accepted holds no place to give back.
        if take(&mut lock(&self.accepted), uuid, oldest).is_some() {
            self.edge.login_abandoned(uuid);
        }
    }

    pub(super) fn login(
        &mut self,
        id: u64,
        token: &[u8],
        mut connection: ConnectionInfo,
        cookies: Vec<(String, Vec<u8>)>,
    ) {
        let Some(PlayerIdentity { profile, remote_ip }) = self.open(token) else {
            let reason = Text::plain("Your identity could not be verified. Try again.");
            let decision = LoginDecision::Refuse(reason);
            // Nobody is named: only an accepted login's UUID is used.
            let uuid = Uuid::nil();
            self.answer(ToProxy::Login { id, uuid, decision });
            return;
        };
        connection.remote_ip = remote_ip;
        if self.leaving.started() {
            let decision = LoginDecision::Refuse(Text::plain("This instance is restarting."));
            let uuid = profile.uuid;
            self.answer(ToProxy::Login { id, uuid, decision });
            return;
        }
        // Refused here, so that a player who switches stays where they are.
        if self.holds.as_ref().is_some_and(|h| !h.available()) {
            let reason = "Your player data is unavailable: the cluster service is away. Try again.";
            let decision = LoginDecision::Refuse(Text::plain(reason));
            let uuid = profile.uuid;
            self.answer(ToProxy::Login { id, uuid, decision });
            return;
        }
        // The bans and whitelist of this instance, which `ban` and `whitelist` change.
        if let Some(refused) = self.access.refusal(profile.uuid, remote_ip) {
            tracing::info!(
                user.name = %profile.name,
                exception.message = ?refused,
                "login refused"
            );
            let decision = LoginDecision::Refuse(Text::plain(refusal(refused)));
            let uuid = profile.uuid;
            self.answer(ToProxy::Login { id, uuid, decision });
            return;
        }
        let request = LoginRequest {
            profile,
            connection,
            cookies,
        };
        let identity = PlayerIdentity {
            profile: request.profile.clone(),
            remote_ip,
        };
        let edge = self.edge.clone();
        let accepted = Arc::clone(&self.accepted);
        let span = tracing::Span::current();
        let answer = async move {
            let uuid = request.profile.uuid;
            // Only a proxy's own plugins pick an instance, and a proxy of the previous
            // release cannot read the answer that names one.
            let decision = match edge.login(request).await {
                LoginDecision::Route(_) => LoginDecision::Allow,
                other => other,
            };
            if decision.allows() {
                lock(&accepted).entry(uuid).or_default().push(identity);
            }
            ToProxy::Login { id, uuid, decision }
        };
        self.request(answer.instrument(span));
    }
}

fn refusal(refused: Refusal) -> String {
    match refused {
        Refusal::Banned(why) => format!("You are banned from this instance. Reason: {why}"),
        Refusal::BannedAddress(why) => {
            format!("Your IP address is banned from this instance. Reason: {why}")
        }
        Refusal::NotWhitelisted => "You are not white-listed on this instance!".to_owned(),
    }
}

fn take(
    accepted: &mut Accepted,
    uuid: Uuid,
    one: impl FnOnce(&mut Vec<PlayerIdentity>) -> Option<PlayerIdentity>,
) -> Option<PlayerIdentity> {
    let logins = accepted.get_mut(&uuid)?;
    let taken = one(logins);
    if logins.is_empty() {
        accepted.remove(&uuid);
    }
    taken
}
