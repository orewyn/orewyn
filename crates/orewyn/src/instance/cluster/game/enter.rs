//! The join of a player that the cluster service keeps: claimed first, then
//! given to the kernel.

use tokio::sync::mpsc;

use super::super::PlayerHolds;
use super::super::protocol::{ToProxy, command_messages};
use super::owners::Owners;
use super::send::send;
use crate::model::{ConnectionInfo, EdgeLink, PlayerCommand, PlayerProfile, Text};
use crate::net::link::LinkSender;

/// A join that waits for the player's data.
pub(super) struct Entry {
    pub(super) edge: EdgeLink,
    pub(super) profile: PlayerProfile,
    pub(super) connection: ConnectionInfo,
    /// The stay, which joins only while it speaks for the player.
    pub(super) owners: Owners,
    pub(super) owner: u64,
}

/// The place of an accepted login, given back if the player never joins.
struct Place<'a>(Option<(&'a EdgeLink, uuid::Uuid)>);

impl Drop for Place<'_> {
    fn drop(&mut self) {
        if let Some((edge, uuid)) = self.0 {
            edge.login_abandoned(uuid);
        }
    }
}

impl Entry {
    /// Gives the player to the kernel once this instance holds them, or kicks
    /// them with the reason why it cannot. Cancelled, it gives both up.
    pub(super) async fn enter(
        self,
        players: &PlayerHolds,
        session: u64,
        sender: &LinkSender,
    ) -> Option<mpsc::Receiver<PlayerCommand>> {
        let uuid = self.profile.uuid;
        let mut place = Place(Some((&self.edge, uuid)));
        let why = match players.admit(uuid).await {
            Ok(admission) => {
                let joined = self.owners.while_owner(uuid, self.owner, || {
                    admission.joined();
                    self.edge
                        .joined(self.profile.clone(), self.connection.clone())
                });
                if joined.is_some() {
                    place.0 = None;
                    return joined;
                }
                // A later stay of the player took over.
                None
            }
            Err(why) => Some(why),
        };
        if let Some(why) = why {
            let kick = PlayerCommand::Kick(Text::plain(why));
            for message in command_messages(session, kick) {
                // A link that is gone ends the stay by itself.
                let _ = send(sender, &message).await;
            }
        }
        let _ = send(sender, &ToProxy::Closed { session }).await;
        None
    }
}
