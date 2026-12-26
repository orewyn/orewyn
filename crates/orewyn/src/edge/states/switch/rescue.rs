//! Moving a player off a game instance whose link to the proxy ended: each
//! instance of the fallback order is asked in turn, until one takes the player
//! ([ADR-0301](../../../../../docs/adr/ADR-0301-players-of-a-lost-instance-move.md)).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::model::{ConnectionInfo, Text};
use crate::net::auth::session::Profile;
use crate::protocol::marker;

use super::{Switching, start};
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::kick::kick;
use crate::edge::states::world;

/// How long a player waits for an instance to take them. It is longer than the
/// 25 seconds after which the service instance gives up the players of an
/// instance that it has not heard from.
// ponytail: fixed; make it a key of `[cluster]` if an admin needs another.
const WITHIN: Duration = Duration::from_secs(60);

const GONE: &str = "The instance that you were on is gone. Moving you to another one.";
const RESTARTING: &str = "The instance that you were on is restarting. Moving you to another one.";
const NOWHERE: &str = "The instance that you were on is gone, and no other one can take you.";

/// A player whose game instance is lost and who is not yet on another.
pub(in crate::edge::states) struct Rescue {
    /// The instances of this round that were not asked yet.
    left: VecDeque<String>,
    until: Instant,
}

impl Rescue {
    /// How long to wait before the next instance is asked.
    pub(in crate::edge::states) const RETRY: Duration = Duration::from_millis(500);

    /// Starts to move a player whom the kernel dropped, if `ctx` is the edge of
    /// a game instance of a proxy and its link ended. Any other drop ends the
    /// connection.
    pub(in crate::edge::states) async fn begin(
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
    ) -> Result<Self, EdgeError> {
        let linked = |name| ctx.shared.game(name);
        let lost = ctx
            .game
            .as_deref()
            .is_some_and(|name| linked(name).is_none_or(|e| !std::ptr::eq(e.as_ref(), ctx)));
        if !lost {
            return Err(EdgeError::Dropped);
        }
        let draining = ctx
            .game
            .as_deref()
            .is_some_and(|name| ctx.shared.draining(name));
        let why = if draining { RESTARTING } else { GONE };
        world::message(io, &Text::plain(why)).await?;
        Ok(Self {
            left: VecDeque::new(),
            until: Instant::now() + WITHIN,
        })
    }

    /// Asks the next instance to take the player, or `None` if it cannot be
    /// asked. Once the time is up, the player is told and disconnected.
    pub(in crate::edge::states) async fn attempt(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        (profile, connection): (&Profile, &ConnectionInfo),
    ) -> Result<Option<Switching>, EdgeError> {
        if Instant::now() >= self.until {
            return kick(io, &Text::plain(NOWHERE)).await.map(|()| None);
        }
        if self.left.is_empty() {
            self.left = ctx.shared.fallbacks().into();
        }
        let Some(name) = self.left.pop_front() else {
            return Ok(None);
        };
        // The lost instance is taken again once it is linked anew.
        let Ok(moving) = start(ctx, None, &name, profile, connection) else {
            return Ok(None);
        };
        for request in moving.requests() {
            io.send(&request).await?;
        }
        Ok(Some(moving))
    }
}
