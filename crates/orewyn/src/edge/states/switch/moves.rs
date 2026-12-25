//! The moves of a player in play: the one that was asked for, and the rescue
//! of a player whose game instance is lost.

use crate::model::{ConnectionInfo, Text};
use crate::net::auth::session::Profile;
use crate::protocol::generated::play::serverbound::CookieResponse;
use crate::protocol::marker;

use super::rescue::Rescue;
use super::{Next, Switching, answer, ask, take};
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::control::Control;

/// What [`Moves::wait`] waited for.
pub(in crate::edge::states) enum Event {
    /// Time to ask the next instance of a rescue.
    Attempt,
    /// An instance answered.
    Answer(Result<Next, Text>),
}

/// The moves of one player on a game instance.
pub(in crate::edge::states) struct Moves {
    switching: Option<Switching>,
    rescue: Option<Rescue>,
    retry: tokio::time::Interval,
}

impl Moves {
    pub(in crate::edge::states) fn new() -> Self {
        Self {
            switching: None,
            rescue: None,
            retry: tokio::time::interval(Rescue::RETRY),
        }
    }

    /// Whether the game instance of the player is lost: nothing answers for it.
    pub(in crate::edge::states) const fn lost(&self) -> bool {
        self.rescue.is_some()
    }

    /// Asks the instance `name` to take the player.
    pub(in crate::edge::states) async fn ask(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        name: &str,
        who: (&Profile, &ConnectionInfo),
    ) -> Result<(), EdgeError> {
        ask(io, ctx, &mut self.switching, name, who).await
    }

    /// Passes on the client's answer to a cookie request.
    pub(in crate::edge::states) fn cookie(&self, response: &CookieResponse) {
        if let Some(moving) = &self.switching {
            moving.cookie(response);
        }
    }

    /// Acts on a closed command queue: see [`Rescue::begin`].
    pub(in crate::edge::states) async fn dropped(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
    ) -> Result<(), EdgeError> {
        self.rescue = Some(Rescue::begin(io, ctx).await?);
        Ok(())
    }

    /// Waits until there is something to do for a move, forever without one.
    pub(in crate::edge::states) async fn wait(&mut self) -> Event {
        if self.switching.is_none() && self.rescue.is_some() {
            self.retry.tick().await;
            return Event::Attempt;
        }
        Event::Answer(answer(&mut self.switching).await)
    }

    /// Acts on it, and returns where the player goes once that is settled.
    pub(in crate::edge::states) async fn handle(
        &mut self,
        event: Event,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        control: &mut Control,
        who: (&Profile, &ConnectionInfo),
    ) -> Result<Option<Next>, EdgeError> {
        match event {
            Event::Attempt => {
                if let Some(rescue) = &mut self.rescue {
                    self.switching = rescue.attempt(io, ctx, who).await?;
                }
                Ok(None)
            }
            Event::Answer(answer) => {
                self.switching = None;
                // A player who is being rescued does not hear of each refusal.
                if self.lost() && answer.is_err() {
                    return Ok(None);
                }
                take(io, ctx, control, answer).await
            }
        }
    }
}
