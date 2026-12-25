//! The join of a player that the cluster service keeps: claimed first, then
//! given to the kernel.

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::super::PlayerHolds;
use super::super::protocol::ToProxy;
use super::owners::Owners;
use super::send::{duplicate_login, kick, send};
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
    /// Cancelled when a newer login ends the stay.
    pub(super) replaced: CancellationToken,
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
        // A newer login also ends the wait for the player's data.
        let why = match self.replaced.run_until_cancelled(players.admit(uuid)).await {
            None => Some(duplicate_login()),
            Some(Ok(admission)) => {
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
                self.replaced.is_cancelled().then(duplicate_login)
            }
            Some(Err(why)) => Some(Text::plain(why)),
        };
        if let Some(why) = why {
            kick(sender, session, why).await;
        }
        let _ = send(sender, &ToProxy::Closed { session }).await;
        None
    }
}
