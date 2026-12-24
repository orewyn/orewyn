//! The place a player holds between the login event and play.

use crate::model::EdgeLink;
use crate::protocol::Uuid;

/// After the kernel accepts a login the player counts as logging in. This
/// guard ends that when the connection does not reach play, however it
/// ends: an error, a timeout or a dropped future.
#[derive(Debug)]
pub(crate) struct LoginSlot<'a> {
    link: &'a EdgeLink,
    player: Option<Uuid>,
}

impl<'a> LoginSlot<'a> {
    /// Holds the place of `player`.
    pub(crate) const fn new(link: &'a EdgeLink, player: Uuid) -> Self {
        Self {
            link,
            player: Some(player),
        }
    }

    /// The player reached play: the play state reports the end from now on.
    pub(crate) fn reached_play(mut self) {
        self.player = None;
    }
}

impl Drop for LoginSlot<'_> {
    fn drop(&mut self) {
        if let Some(player) = self.player.take() {
            self.link.login_abandoned(player);
        }
    }
}
